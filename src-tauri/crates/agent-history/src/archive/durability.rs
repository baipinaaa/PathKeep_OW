//! Responsibilities: make the standalone format marker and key envelope durable.
//! Not responsible for: database WAL durability, encryption or general-purpose file replacement.
use std::{
    fs::{File, OpenOptions},
    io,
    path::Path,
};

pub(super) fn sync_file(path: &Path) -> io::Result<()> {
    // Windows flushes only through a handle that may write: `FlushFileBuffers` requires
    // `GENERIC_WRITE` and refuses a read-only handle.
    full_sync(&OpenOptions::new().read(true).write(true).open(path)?)
}

pub(super) fn sync_directory(_path: &Path) -> io::Result<()> {
    // Windows directory handles do not support FlushFileBuffers. File contents
    // still receive the strongest std-supported sync before their references publish.
    Ok(())
}

fn full_sync(file: &File) -> io::Result<()> {
    file.sync_all()
}
