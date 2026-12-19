//! Responsibilities: pin the folder and git observations a run records (contract §4):
//! `folders`, git facts read from `.git` files only, userinfo stripped, symlinks and
//! oversized files not read, and `--no-git`.
//! Not responsible for: seen/missing sources or which record field names a folder
//! (run_observations.rs).
//! Failure modes: an unchanged folder is stored again or changes are not newest first;
//! a worktree reports its own git dir; a remote URL keeps its token; a symlinked `.git`,
//! `HEAD` or `config` is followed; a git file over 1 MiB is read; `--no-git`
//! reads git files; `git` is executed.
#[allow(dead_code)]
mod support;

use serde_json::{Value, json};
use std::fs;
use std::path::Path;
use support::fixtures::pi;
use support::harness::{canonical_root as base, folders, same_place};
use support::native::*;
// `args` and `write` serve only the unix-only tests.
#[cfg_attr(not(unix), allow(unused_imports))]
use support::{Case, archive_contains, args, write};

fn source_arg(harness: &str, root: &Path) -> Vec<String> {
    vec!["--source".into(), format!("{harness}={}", root.display())]
}

fn backup(case: &mut Case, sources: &[String]) -> Value {
    let mut arguments = sources.to_vec();
    arguments.push("--execute".into());
    case.call("backup", arguments)
}


#[test]
fn a_linked_worktree_reports_the_main_repository_as_its_common_dir() {
    let mut case = Case::new("contract-worktree-observation");
    let main = base(&case).join("repositories/main");
    let worktree = base(&case).join("repositories/main-feature");
    fs::create_dir_all(&worktree).unwrap();
    let git =
        git_repository(&main, "main", &[("origin", "https://example.invalid/synthetic/main.git")]);
    git_worktree(&git, "main-feature", &worktree, "feature-worktree");
    let root = base(&case).join("pi");
    pi(&root, worktree.to_str().unwrap(), "pi-in-worktree", "worktreeneedle");
    case.fixture(json!({"seed":"contract-worktree-observation-v1","private_data":false}));
    case.init();
    let report = backup(&mut case, &source_arg("pi", &root));
    case.equal("backup captures the file", report["captured"].clone(), json!(1));
    let entries = folders(&mut case, Some(&worktree));
    case.equal("one observation", json!(entries.len()), json!(1));
    let observed = &entries[0]["git"];
    case.truth("top_level is the worktree", same_place(&observed["top_level"], &worktree));
    case.truth(
        "common_dir is the main repository's git dir",
        same_place(&observed["common_dir"], &git),
    );
    case.equal("the worktree's own branch", observed["branch"].clone(), json!("feature-worktree"));
    case.equal(
        "remotes of the main repository",
        observed["remotes"].clone(),
        json!(["https://example.invalid/synthetic/main.git"]),
    );
}

#[test]
fn remote_urls_are_stored_without_userinfo() {
    let mut case = Case::unencrypted("contract-remote-userinfo");
    let repository = base(&case).join("projects/credentials");
    fs::create_dir_all(&repository).unwrap();
    git_repository(
        &repository,
        "main",
        &[
            ("origin", "https://synthetic-user:tokenuserinfoneedle@example.invalid/a/b.git"),
            ("mirror", "http://mirroruserinfoneedle@example.invalid/c.git"),
        ],
    );
    let root = base(&case).join("pi");
    pi(&root, repository.to_str().unwrap(), "pi-with-token-remote", "remoteneedle");
    case.fixture(json!({"seed":"contract-remote-userinfo-v1","private_data":false}));
    let control = case.control(source_arg("pi", &root));
    case.equal("control captures the file", control.backup["captured"].clone(), json!(1));
    case.init();
    backup(&mut case, &source_arg("pi", &root));
    let entries = folders(&mut case, Some(&repository));
    let mut remotes = entries[0]["git"]["remotes"].as_array().cloned().unwrap_or_default();
    remotes.sort_by_key(Value::to_string);
    case.equal(
        "userinfo is removed",
        json!(remotes),
        json!(["http://example.invalid/c.git", "https://example.invalid/a/b.git"]),
    );
    case.truth(
        "the stored remote is findable, so the scan can fail",
        archive_contains(&case.archive, b"example.invalid/a/b.git"),
    );
    for secret in ["tokenuserinfoneedle", "mirroruserinfoneedle", "synthetic-user"] {
        case.truth(
            "userinfo appears in no archive file",
            !archive_contains(&case.archive, secret.as_bytes()),
        );
    }
}
