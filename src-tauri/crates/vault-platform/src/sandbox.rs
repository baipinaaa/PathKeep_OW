//! Non-distribution sandbox for Windows Task Scheduler state that outlives the process.
//!
//! `tauri dev`, `bun run dev:demo` and the desktop-bridge E2E run non-distribution builds
//! under the developer's own account. Without a sandbox, installing the backup schedule
//! there registers a real Task Scheduler task under the development label.
//!
//! When [`SANDBOX_DIR_ENV`] names a directory in a non-distribution build, scheduler
//! integrations keep their state in files under it and never call `schtasks`. Plan
//! generation, XML contents, audit files and status parsing still run. Distribution
//! builds ignore the variable, the same way they ignore the keyring redirect in
//! `test_support`.
//!
//! ## Responsibilities
//! - Decide whether the sandbox is active.
//! - Name the sub-directory Task Scheduler state keeps in.
//!
//! ## Not responsible for
//! - Emulating Task Scheduler. `scheduler/windows.rs` owns that.
//! - The keyring redirect (`PATHKEEP_PLATFORM_TEST_KEYRING_DIR`), which is set
//!   separately.

use std::{ffi::OsString, path::PathBuf};

/// Directory that receives scheduler state in development builds.
pub const SANDBOX_DIR_ENV: &str = "PATHKEEP_PLATFORM_TEST_SANDBOX_DIR";

/// Moves PathKeep's whole project root; set by tests, `dev:demo` and the E2E run.
///
/// Shares the root override name used by `vault_build` and `vault_core::config`.
pub const PROJECT_ROOT_OVERRIDE_ENV: &str = "CHB_PROJECT_ROOT";

/// Sub-directory holding one XML file per registered Task Scheduler task.
pub(crate) const TASK_SCHEDULER_SUBDIR: &str = "TaskScheduler";

/// Returns the sandbox directory when this is a non-distribution build and the variable is set.
pub fn sandbox_dir() -> Option<PathBuf> {
    sandbox_dir_with_policy(
        !vault_build::CURRENT.is_distribution(),
        std::env::var_os(SANDBOX_DIR_ENV),
    )
}

/// Applies the sandbox rules to an explicit build profile and variable value.
///
/// Split out so tests can check the release behaviour from a development test binary.
pub(crate) fn sandbox_dir_with_policy(
    allow_test_overrides: bool,
    value: Option<OsString>,
) -> Option<PathBuf> {
    if !allow_test_overrides {
        return None;
    }
    let value = value?;
    if value.to_string_lossy().trim().is_empty() {
        return None;
    }
    Some(PathBuf::from(value))
}

/// Fails when a development build is about to reach the real Windows scheduler
/// from a run that moved its project root but has no sandbox.
pub fn ensure_native_os_allowed(service: &str) -> anyhow::Result<()> {
    native_os_guard_with_policy(
        !vault_build::CURRENT.is_distribution(),
        std::env::var_os(PROJECT_ROOT_OVERRIDE_ENV),
        std::env::var_os(SANDBOX_DIR_ENV),
        service,
    )
}

/// Applies the guard rules to an explicit build profile and variable values.
///
/// Split out so tests can check the release behaviour from a development test binary.
pub(crate) fn native_os_guard_with_policy(
    allow_test_overrides: bool,
    project_root: Option<OsString>,
    sandbox: Option<OsString>,
    service: &str,
) -> anyhow::Result<()> {
    if !allow_test_overrides || sandbox_dir_with_policy(allow_test_overrides, sandbox).is_some() {
        return Ok(());
    }
    let Some(root) = project_root.filter(|value| !value.to_string_lossy().trim().is_empty()) else {
        return Ok(());
    };
    anyhow::bail!(
        "Refusing to touch the real {service}: this development build uses the project root {} \
         ({PROJECT_ROOT_OVERRIDE_ENV}) but {SANDBOX_DIR_ENV} is not set, so it would read or \
         change your own installed PathKeep. Set {SANDBOX_DIR_ENV} to a scratch folder.",
        PathBuf::from(root).display()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn development_override_requires_an_os_sandbox() {
        let error = native_os_guard_with_policy(
            true,
            Some(OsString::from("C:\\Temp\\pk-root")),
            None,
            "Task Scheduler",
        )
        .expect_err("development build with a moved root and no sandbox must refuse");
        let message = error.to_string();
        assert!(message.contains("Task Scheduler"), "{message}");
        assert!(message.contains(PROJECT_ROOT_OVERRIDE_ENV), "{message}");
        assert!(message.contains(SANDBOX_DIR_ENV), "{message}");
        assert!(message.contains("pk-root"), "{message}");

        // A blank sandbox value is unset, so it does not lift the guard.
        assert!(
            native_os_guard_with_policy(
                true,
                Some(OsString::from("C:\\Temp\\pk-root")),
                Some(OsString::from(" ")),
                "Task Scheduler",
            )
            .is_err()
        );
    }

    #[test]
    fn distribution_build_ignores_the_os_sandbox() {
        assert_eq!(sandbox_dir_with_policy(false, Some(OsString::from("C:\\Temp\\sandbox"))), None);
    }
}
