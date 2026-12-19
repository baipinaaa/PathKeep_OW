//! Tests for the debug scheduler sandbox (`crate::sandbox`).
//!
//! Each test walks a whole apply → status → remove cycle through the public
//! scheduler API with the sandbox on, and checks that no native Task Scheduler
//! call is made and no state lands outside the sandbox.
//! The round trips need a debug build. That a release build ignores the
//! sandbox is checked in `crate::sandbox`.

#![cfg_attr(not(debug_assertions), allow(unused_imports, dead_code))]

use super::*;
use crate::sandbox::{SANDBOX_DIR_ENV, TASK_SCHEDULER_SUBDIR};
use crate::test_support::{env_lock, restore_env_var};
use std::ffi::OsString;
use tempfile::tempdir;

/// Sets env vars for one test and restores them on drop, even after a panic.
struct EnvVars(Vec<(&'static str, Option<OsString>)>);

impl EnvVars {
    fn remove(names: &[&'static str]) -> Self {
        let saved = names.iter().map(|name| (*name, std::env::var_os(name))).collect();
        for name in names {
            unsafe { std::env::remove_var(name) };
        }
        Self(saved)
    }

    fn set(vars: &[(&'static str, &std::ffi::OsStr)]) -> Self {
        let saved = vars.iter().map(|(name, _)| (*name, std::env::var_os(name))).collect();
        for (name, value) in vars {
            unsafe { std::env::set_var(name, value) };
        }
        Self(saved)
    }
}

impl Drop for EnvVars {
    fn drop(&mut self) {
        for (name, value) in &self.0 {
            restore_env_var(name, value.as_deref());
        }
    }
}

fn params() -> ScheduleParameters {
    ScheduleParameters { due_after_hours: 72.0, check_interval_hours: 6.0 }
}

#[test]
#[cfg(debug_assertions)]
fn windows_sandbox_round_trip_never_reaches_schtasks() {
    let _guard = env_lock().lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let dir = tempdir().expect("tempdir");
    let sandbox = dir.path().join("sandbox");
    let _env = EnvVars::set(&[(SANDBOX_DIR_ENV, sandbox.as_os_str())]);
    let paths = vault_core::config::project_paths_with_root(&dir.path().join("project"));
    let executable = Path::new("C:/Program Files/PathKeep/pathkeep-desktop.exe");
    let native_calls_before = native_call_count();

    let missing = schedule_status(Some("windows"), executable, &paths, &params()).expect("status");
    assert_eq!(missing.install_state, "not-installed");

    let plan = preview_schedule(Some("windows"), executable, &paths, &params()).expect("plan");
    let applied = apply_schedule(&plan, &paths).expect("apply");
    assert!(applied.applied, "{}", applied.message);
    let task_file = sandbox.join(TASK_SCHEDULER_SUBDIR).join(format!("{}.xml", plan.label));
    assert!(task_file.is_file());

    let installed =
        schedule_status(Some("windows"), executable, &paths, &params()).expect("status");
    assert_eq!(installed.install_state, "installed");

    let removed = remove_schedule(&plan, &paths).expect("remove");
    assert!(removed.applied);
    assert!(!task_file.exists());
    let removed_again = remove_schedule(&plan, &paths).expect("remove again");
    assert!(!removed_again.applied);
    assert_eq!(removed_again.step_results[0].status, "ok", "not-found reads as already removed");

    assert_eq!(native_call_count(), native_calls_before, "a native schtasks call happened");
}

#[test]
fn without_the_sandbox_scheduler_calls_go_to_the_native_layer() {
    // The counter itself must work, or the zero-call assertions above prove nothing.
    let _guard = env_lock().lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let dir = tempdir().expect("tempdir");
    let _env = EnvVars::remove(&[SANDBOX_DIR_ENV, crate::sandbox::PROJECT_ROOT_OVERRIDE_ENV]);
    let paths = vault_core::config::project_paths_with_root(dir.path());
    let before = native_call_count();

    let status = schedule_status(Some("windows"), Path::new("C:/pk.exe"), &paths, &params());

    status.expect("status");
    assert_eq!(native_call_count(), before + 1);
}

/// A run that moved its project root but forgot the sandbox must not read or
/// change the real scheduler (`crate::sandbox` failure mode 7).
#[test]
#[cfg(debug_assertions)]
fn moved_project_root_without_a_sandbox_never_reaches_the_native_scheduler() {
    use crate::sandbox::PROJECT_ROOT_OVERRIDE_ENV;
    let _guard = env_lock().lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let dir = tempdir().expect("tempdir");
    let project = dir.path().join("project");
    let original_sandbox = std::env::var_os(SANDBOX_DIR_ENV);
    unsafe { std::env::remove_var(SANDBOX_DIR_ENV) };
    let _env = EnvVars::set(&[(PROJECT_ROOT_OVERRIDE_ENV, project.as_os_str())]);
    let paths = vault_core::config::project_paths_with_root(&project);
    let executable = Path::new("C:/Program Files/PathKeep/pathkeep-desktop.exe");
    let native_calls_before = native_call_count();

    let plan = preview_schedule(Some("windows"), executable, &paths, &params()).expect("preview");
    let refused = [
        schedule_status(Some("windows"), executable, &paths, &params()).map(|_| ()),
        apply_schedule(&plan, &paths).map(|_| ()),
        remove_schedule(&plan, &paths).map(|_| ()),
        repair_schedule(&plan, &paths).map(|_| ()),
    ];
    restore_env_var(SANDBOX_DIR_ENV, original_sandbox.as_deref());

    for result in refused {
        let message = result.expect_err("must refuse").to_string();
        assert!(message.contains(SANDBOX_DIR_ENV), "{message}");
    }
    assert!(!paths.audit_repo_path.join("scheduler").exists(), "an audit file was written");
    assert_eq!(native_call_count(), native_calls_before, "a native scheduler call happened");
}
