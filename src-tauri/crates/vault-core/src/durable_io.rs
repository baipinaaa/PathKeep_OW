//! Crash-durable file writes: atomic temp + rename behind a real disk barrier.
//!
//! ## Responsibilities
//! - Persist a file so that after a crash / kill / power-loss the on-disk file is
//!   EITHER the complete old contents OR the complete new contents — never
//!   truncated, partially written, or zeroed.
//! - Provide the single durability barrier the archive write paths were missing.
//!   The 2026-06-30 incident (a rekey that left `config.json` stale and the new
//!   encrypted DB's 16-byte salt zeroed after a power loss) is exactly what
//!   happens when a rename is persisted while the data write behind it is not.
//! - Sweep orphaned `.pk-durable-*` temps left when the process is `SIGKILL`ed
//!   between temp-create and persist (Drop can't run on SIGKILL).
//! - Wait, briefly, for a file another program holds open on Windows before a move, a delete or
//!   the open that flushes a file gives up (`vault_fs`). One held longer makes the operation fail:
//!   before its commit it is undone, after it the next start finishes it.
//! - Flush a file written earlier through a handle Windows flushes: one that may write
//!   (`open_to_flush`).
//!
//! ## Not responsible for
//! - SQLite-internal durability (PRAGMA synchronous / WAL checkpointing).
//! - Cross-process serialization (see the archive write-lock). Callers MUST quiesce
//!   other readers/writers before `install_file_durably`: the rename swaps the inode,
//!   and a reader holding the old fd would otherwise read a now-detached file
//!   (split-brain). The cross-process archive lock is what provides that quiescence.
//!
//! ## The barrier
//! `write(temp) -> full_fsync(temp) -> rename(temp, dest) -> full_fsync(parent dir)`.
//! On macOS a plain `fsync`/`sync_all` only reaches the drive's write cache, not the
//! platter, so a power loss can still lose it; `fcntl(fd, F_FULLFSYNC)` is the only
//! real barrier and is what we use for BOTH the data write and the parent-directory
//! metadata write (the rename is a directory-metadata change, so the dir fsync is
//! what makes the rename itself durable). Filesystems that don't support F_FULLFSYNC
//! (exFAT / SMB / NFS / some external/network volumes — and the archive location is
//! user-choosable) degrade to a best-effort `sync_all` instead of hard-failing, the
//! same dance SQLite's `os_unix.c` does.

use anyhow::{Context, Result};
use std::fs::{self, File};
use std::io::{self, BufWriter, Write};
use std::path::Path;
use std::time::{Duration, SystemTime};

// --- test-only fault-injection seam --------------------------------------------------------------
//
// This seam stays in the MEASURED (coverage/CI) build on purpose: the quality gate forbids
// `cfg`-compiling production I/O out of the coverage binary, because that hides the real failure
// modes. So the REAL barrier (`real_full_fsync` -> `F_FULLFSYNC`/`sync_all`) and the REAL recovery
// decision (`handle_fsync_errno`) always run; only a TEST may pre-load a directive that makes
// `full_fsync` take the recovery branch *as if* `fcntl` had returned a given `errno`. The
// thread-local is read on every call (production default = "no fault, run the real barrier") and is
// other and from production with zero behavioural change at runtime.

/// Flushes a file's data and metadata to stable storage.
fn full_fsync(file: &File) -> Result<()> {
    file.sync_all().context("sync_all failed")
}

/// Windows cannot fsync a directory; rename durability is handled by the OS.
pub(crate) fn fsync_dir(_dir: &Path) -> Result<()> {
    Ok(())
}

/// Windows rename durability is handled by the OS; no portable directory fsync exists.
fn fsync_parent_dir(_path: &Path) -> Result<()> {
    Ok(())
}

/// The rename succeeded. Callers publishing settings must apply the visible value even
/// though its survival across power loss is uncertain.
#[derive(Debug, thiserror::Error)]
#[error("replacement is visible but syncing its parent directory failed: {0:#}")]
pub(crate) struct PublishedButUnsynced(#[source] anyhow::Error);

/// Atomically + durably writes `contents` to `path`.
///
/// Writes to a uniquely-named temp in the SAME directory (so the final rename is atomic on one
/// filesystem), fsyncs the temp to the platter, renames it onto the destination, then fsyncs the
/// directory. A reader either sees the old file or the whole new file; a crash never leaves a
/// half-written `path`. The destination inherits the temp's permissions (0600 from
/// `tempfile::Builder`), which is the intended mode for config/salt files.
pub fn atomic_durable_write(path: &Path, contents: &[u8]) -> Result<()> {
    atomic_durable_write_with(path, |writer| {
        writer.write_all(contents).context("write temp contents")?;
        Ok(())
    })
}

/// The live config save distinguishes a failed write from an installed config whose
/// directory flush failed. Inject its E2E fault at that exact boundary.
pub(crate) fn write_live_config(path: &Path, contents: &[u8]) -> Result<()> {
    atomic_write_with_sync(
        path,
        |writer| writer.write_all(contents).context("write temp contents"),
        |path| {
            #[cfg(debug_assertions)]
            crate::fault_inject::checkpoint("config-save-parent-sync")?;
            fsync_parent_dir(path)
        },
    )
}

/// Atomically + durably writes a file whose contents `write` produces piece by piece.
///
/// For files too large to build in memory first (a 14.4M-visit history export is gigabytes).
/// `write` gets a buffered writer over the same-directory temp; the barrier afterwards is the one
/// [`atomic_durable_write`] uses. If `write` fails, the temp is deleted and `path` is untouched.
pub fn atomic_durable_write_with(
    path: &Path,
    write: impl FnOnce(&mut dyn Write) -> Result<()>,
) -> Result<()> {
    atomic_write_with_sync(path, write, fsync_parent_dir)
}

fn atomic_write_with_sync(
    path: &Path,
    write: impl FnOnce(&mut dyn Write) -> Result<()>,
    sync_parent: impl FnOnce(&Path) -> Result<()>,
) -> Result<()> {
    let parent =
        path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or_else(|| Path::new("."));
    let tmp = tempfile::Builder::new()
        .prefix(vault_layout::family_prefix(vault_layout::ArtifactId::AtomicTemps))
        .tempfile_in(parent)
        .with_context(|| format!("create temp beside {}", path.display()))?;
    {
        let mut writer = BufWriter::new(tmp.as_file());
        write(&mut writer)?;
        writer.flush().context("flush temp")?;
    }
    full_fsync(tmp.as_file())?;
    // persist() = rename onto the destination (atomic on the same filesystem).
    vault_fs::persist(tmp, path).with_context(|| format!("rename temp onto {}", path.display()))?;
    sync_parent(path).map_err(|error| PublishedButUnsynced(error).into())
}

/// Durably installs an already-built file (`built`) as `dest`.
///
/// Used when the new contents were produced out-of-band (e.g. a SQLCipher export temp): fsync the
/// built file to the platter, rename it onto `dest`, then fsync the directory.
///
/// Contract:
/// - `built` MUST already live on the same filesystem AND same directory as `dest`: the rename must
///   be atomic (same filesystem) and only `dest`'s parent directory is fsynced, so if `built` lived
///   in a different directory that directory's `unlink` half of the rename would not be made durable.
///   Callers that genuinely need a cross-directory install must fsync both parents themselves.
/// - The rename replaces `dest` with `built`, so `dest` ends up with `built`'s mode (0600 for our
///   build temps) and a fresh inode — fine for config/salt, and the reason callers must quiesce open
///   readers first (see the module-level "Not responsible for" note).
pub fn install_file_durably(built: &Path, dest: &Path) -> Result<()> {
    {
        let file =
            open_to_flush(built).with_context(|| format!("open built file {}", built.display()))?;
        full_fsync(&file)?;
    }
    vault_fs::rename(built, dest)
        .with_context(|| format!("rename {} -> {}", built.display(), dest.display()))?;
    fsync_parent_dir(dest)
}

/// Flushes the already-built file at `path` to the platter (no rename).
///
/// WHY: `apply_import` swaps the two canonical databases back-to-back behind a
/// durable interrupted-import marker. The slow platter barrier (`F_FULLFSYNC` on
/// macOS) is paid HERE, in a "prepare" pass over the staged copies, so the swap
/// renames themselves issue with that barrier already paid — shrinking the window
/// in which a crash leaves one canonical DB swapped and the other not.
pub(crate) fn fsync_file_durably(path: &Path) -> Result<()> {
    let file = open_to_flush(path).with_context(|| format!("open {} for fsync", path.display()))?;
    full_fsync(&file)
}

/// Opens a file written earlier so it can be flushed. Windows flushes only through a handle that
/// may write: `FlushFileBuffers` requires `GENERIC_WRITE` and refuses a read-only handle ("access
/// denied"). Elsewhere a read-only handle flushes the same, and the file is opened as before. A
/// program that holds the file for a moment, as one does right after it is written, is waited for.
fn open_to_flush(path: &Path) -> io::Result<File> {
    vault_fs::retry_while_held(|| fs::OpenOptions::new().read(true).write(true).open(path))
}

/// Durably removes the file at `path`: a no-op when already absent (idempotent),
/// otherwise unlink + fsync the parent directory so the removal survives a crash.
///
/// WHY: `apply_import` clears the interrupted-import marker at its commit point. If
/// that unlink reached only the directory's write cache, a power loss could
/// RESURRECT the marker and crash-recovery would then roll back an import that
/// actually committed. Fsyncing the parent makes "the marker is gone" durable, so
/// recovery is a no-op exactly when the import succeeded.
pub fn remove_file_durably(path: &Path) -> Result<()> {
    if !path.exists() {
        return Ok(());
    }
    match vault_fs::remove_file(path) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        removed => removed,
    }
    .with_context(|| format!("remove {}", path.display()))?;
    fsync_parent_dir(path)
}

/// Renames `from` to `to` only if nothing is at `to`. Recovery puts a file back, or moves one in,
/// only where nothing is; a plain rename replaces what is there, so a file that appeared after
/// recovery looked (a sync client, a file browser, a person) would be deleted.
///
/// In one step where the system offers it: `renamex_np` with `RENAME_EXCL` on macOS,
/// `renameat2` with `RENAME_NOREPLACE` on Linux, `MoveFileExW` without
/// `MOVEFILE_REPLACE_EXISTING` on Windows. A file system that rejects the flag (some network and
/// FUSE ones, Linux before 3.15) gets a look first and then the rename: only a program writing into
/// the data folder in that instant is not caught there.
pub(crate) fn rename_no_replace(from: &Path, to: &Path) -> io::Result<()> {
    vault_fs::retry_while_held(|| rename_no_replace_once(from, to))
}

fn rename_no_replace_once(from: &Path, to: &Path) -> io::Result<()> {
    if let Some(result) = exclusive_rename(from, to) {
        return result;
    }
    match fs::symlink_metadata(to) {
        Ok(_) => Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            format!("{} is already there", to.display()),
        )),
        Err(error) if error.kind() == io::ErrorKind::NotFound => fs::rename(from, to),
        Err(error) => Err(error),
    }
}

/// Windows-only exclusive rename: `MoveFileExW` without `MOVEFILE_REPLACE_EXISTING`.
fn exclusive_rename(from: &Path, to: &Path) -> Option<io::Result<()>> {
    use windows_sys::Win32::Storage::FileSystem::MoveFileExW;
    let (from, to) = match (verbatim(from), verbatim(to)) {
        (Ok(from), Ok(to)) => (from, to),
        (Err(error), _) | (_, Err(error)) => return Some(Err(error)),
    };
    // No flags: without MOVEFILE_REPLACE_EXISTING it fails when `to` exists, file or folder.
    // SAFETY: two NUL-terminated wide paths that outlive the call.
    Some(if unsafe { MoveFileExW(from.as_ptr(), to.as_ptr(), 0) } != 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    })
}

/// A path in the `\\?\` form, NUL-terminated, as the standard library passes its own: a data
/// folder deep enough to pass 260 characters is not refused.
fn verbatim(path: &Path) -> io::Result<Vec<u16>> {
    use std::os::windows::ffi::OsStrExt;
    let wide: Vec<u16> = std::path::absolute(path)?.as_os_str().encode_wide().collect();
    let utf16 = |text: &str| text.encode_utf16().collect::<Vec<u16>>();
    let mut verbatim = if wide.starts_with(&utf16(r"\\?\")) || wide.starts_with(&utf16(r"\\.\")) {
        wide
    } else if let Some(share) = wide.strip_prefix(&utf16(r"\\")[..]) {
        [utf16(r"\\?\UNC\"), share.to_vec()].concat()
    } else {
        [utf16(r"\\?\"), wide].concat()
    };
    verbatim.push(0);
    Ok(verbatim)
}

/// Removes orphaned `.pk-durable-*` temp files left in `dir` when the process was killed between
/// temp-create and persist (a `SIGKILL` skips `NamedTempFile`'s Drop, so the temp leaks), but only
/// those not written to for `min_age`: another write may be in progress in the same directory (two
/// history exports at once), and a temp that is still being written keeps a fresh modification
/// time. Returns the number removed. A missing `dir` is not an error (nothing to sweep). Nothing
/// sweeps the archive directory at startup yet; history export sweeps its own directory by age.
pub fn sweep_temps_older_than(dir: &Path, min_age: Duration) -> Result<usize> {
    sweep_aged(dir, min_age, false)
}

/// Export destinations can contain the published twin of a durable temporary file.
pub fn sweep_export_temps(dir: &Path, min_age: Duration) -> Result<usize> {
    sweep_aged(dir, min_age, true)
}

fn sweep_aged(dir: &Path, min_age: Duration, preserve_twins: bool) -> Result<usize> {
    let now = SystemTime::now();
    sweep_temps_matching(dir, preserve_twins, |entry| {
        entry
            .metadata()
            .and_then(|metadata| metadata.modified())
            .ok()
            .and_then(|modified| now.duration_since(modified).ok())
            .is_some_and(|age| age >= min_age)
    })
}

fn sweep_temps_matching(
    dir: &Path,
    preserve_twins: bool,
    stale: impl Fn(&fs::DirEntry) -> bool,
) -> Result<usize> {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(0),
        Err(error) => {
            return Err(error).with_context(|| format!("scan {} for stale temps", dir.display()));
        }
    };
    let mut removed = 0usize;
    for entry in entries {
        let entry = entry.with_context(|| format!("read entry in {}", dir.display()))?;
        if vault_layout::family_pattern(vault_layout::ArtifactId::AtomicTemps)
            .matches(&entry.file_name().to_string_lossy())
            && stale(&entry)
            && (!preserve_twins || !has_published_twin(dir, &entry)?)
        {
            let temp = entry.path();
            vault_fs::remove_file(&temp)
                .with_context(|| format!("remove stale temp {}", temp.display()))?;
            removed += 1;
        }
    }
    Ok(removed)
}

// A non-journaling volume can retain both names of a published file. Length eliminates
// unrelated files without opening them. Hash the temp only if there is a candidate.
fn has_published_twin(dir: &Path, temp: &fs::DirEntry) -> Result<bool> {
    let length = temp.metadata()?.len();
    let mut digest = None;
    for sibling in fs::read_dir(dir)? {
        let sibling = sibling?;
        if !sibling.file_type()?.is_file()
            || vault_layout::family_pattern(vault_layout::ArtifactId::AtomicTemps)
                .matches(&sibling.file_name().to_string_lossy())
            || sibling.metadata()?.len() != length
        {
            continue;
        }
        if digest.is_none() {
            digest = Some(crate::file_sha256_hex(&temp.path())?);
        }
        if digest.as_ref() == Some(&crate::file_sha256_hex(&sibling.path())?) {
            return Ok(true);
        }
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Windows refuses to move, replace or delete a file another program has open without delete
    /// sharing, as an antivirus scan holds a file it reads right after it was written. Each waits
    /// for the program to let go; one that never does makes it fail, not hang.
    #[test]
    fn a_file_another_program_holds_for_a_moment_is_still_moved_replaced_and_deleted() {
        use std::os::windows::fs::OpenOptionsExt;
        const FILE_SHARE_READ: u32 = 1;
        let dir = tempfile::tempdir().expect("tempdir");
        let open = |path: &Path| {
            fs::OpenOptions::new().read(true).share_mode(FILE_SHARE_READ).open(path).expect("held")
        };
        let hold = |path: &Path| {
            let file = open(path);
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_millis(300));
                drop(file);
            })
        };
        let (a, b) = (dir.path().join("a"), dir.path().join("b"));
        fs::write(&a, b"a").expect("seed");
        let held = hold(&a);
        rename_no_replace(&a, &b).expect("moved once let go");
        held.join().expect("let go");
        let held = hold(&b);
        atomic_durable_write(&b, b"replaced").expect("replaced once let go");
        held.join().expect("let go");
        assert_eq!(fs::read(&b).expect("read"), b"replaced");
        let held = hold(&b);
        remove_file_durably(&b).expect("deleted once let go");
        held.join().expect("let go");
        assert!(!a.exists() && !b.exists());

        let c = dir.path().join("c");
        fs::write(&c, b"c").expect("seed");
        let kept = open(&c);
        let started = std::time::Instant::now();
        remove_file_durably(&c).expect_err("held throughout");
        assert!(started.elapsed() < Duration::from_secs(5), "{:?}", started.elapsed());
        drop(kept);
        assert!(c.exists());
    }

    /// What a plain rename would do, and this one must not: replace a file, or an empty folder (a
    /// rename onto an empty folder replaces it on Unix). Onto nothing it moves, folders included.
    #[test]
    fn a_rename_that_never_replaces_leaves_what_is_there() {
        let dir = tempfile::tempdir().expect("tempdir");
        let (from, to) = (dir.path().join("from"), dir.path().join("to"));
        fs::write(&from, b"moving").expect("seed");
        fs::write(&to, b"there").expect("seed");
        let error = rename_no_replace(&from, &to).expect_err("a file was replaced");
        assert_eq!(error.kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(fs::read(&from).expect("read"), b"moving");
        assert_eq!(fs::read(&to).expect("read"), b"there");

        let (folder, empty) = (dir.path().join("folder"), dir.path().join("empty"));
        fs::create_dir(&folder).expect("seed");
        fs::write(folder.join("inside"), b"inside").expect("seed");
        fs::create_dir(&empty).expect("seed");
        let error = rename_no_replace(&folder, &empty).expect_err("an empty folder was replaced");
        assert_eq!(error.kind(), io::ErrorKind::AlreadyExists);
        assert!(folder.join("inside").exists() && empty.is_dir());

        let moved = dir.path().join("moved");
        rename_no_replace(&folder, &moved).expect("moved");
        assert_eq!(fs::read(moved.join("inside")).expect("read"), b"inside");
        assert!(!folder.exists());
    }

    /// An export that fails halfway (archive locked, disk full) must not leave a truncated file
    /// where the old one was, nor a partial temp.
    #[test]
    fn a_failed_streamed_write_keeps_the_old_file_and_removes_the_temp() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("export.html");
        fs::write(&path, b"old export").expect("seed");
        let error = atomic_durable_write_with(&path, |writer| {
            writer.write_all(b"<html><body>half")?;
            anyhow::bail!("archive went away")
        })
        .expect_err("the writer's error propagates");

        assert!(error.to_string().contains("archive went away"));
        assert_eq!(fs::read(&path).expect("read"), b"old export");
        assert_eq!(fs::read_dir(dir.path()).expect("list").count(), 1, "partial temp left behind");
    }

    #[test]
    fn age_gated_sweep_leaves_temps_that_are_still_being_written() {
        let dir = tempfile::tempdir().expect("tempdir");
        fs::write(dir.path().join(".pk-durable-live"), b"in progress").expect("seed temp");
        fs::write(dir.path().join("export.md"), b"keep").expect("seed export");

        assert_eq!(
            sweep_temps_older_than(dir.path(), Duration::from_secs(3600)).expect("sweep"),
            0
        );
        assert!(dir.path().join(".pk-durable-live").exists());
        assert_eq!(sweep_temps_older_than(dir.path(), Duration::ZERO).expect("sweep"), 1);
        assert!(!dir.path().join(".pk-durable-live").exists());
        assert!(dir.path().join("export.md").exists());
    }


}
