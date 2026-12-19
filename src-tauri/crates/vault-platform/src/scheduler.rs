//! Native Windows Task Scheduler adapter.
//!
//! PathKeep's schedule contract is explicit preview/manual/apply/remove/verify.
//! This facade keeps the worker-facing API stable while Windows-specific
//! behavior lives in `scheduler/windows.rs`.

mod audit;
#[cfg(test)]
mod sandbox_tests;
mod windows;

use crate::test_support::schedule_label;
use anyhow::Result;
use chrono::Utc;
use serde::Serialize;
use std::{
    fs,
    path::{Path, PathBuf},
    time::Duration,
};
use vault_core::{
    ProjectPaths,
    models::{ApplyResult, SchedulePlan, ScheduleStatus},
};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
/// Requested backup and check intervals. The native grid is resolved by `wake_interval`.
pub struct ScheduleParameters {
    pub due_after_hours: f64,
    pub check_interval_hours: f64,
}

impl From<&vault_core::AppConfig> for ScheduleParameters {
    fn from(config: &vault_core::AppConfig) -> Self {
        let check = config.schedule_check_interval_hours as f64;
        Self {
            due_after_hours: config.due_after_hours,
            check_interval_hours: if config.due_after_hours.is_finite()
                && config.due_after_hours > 0.0
            {
                config.due_after_hours.min(check)
            } else {
                check
            },
        }
    }
}

impl ScheduleParameters {
    /// The interval written to the native schedule, also used for the due-only half-wake
    /// allowance.
    pub fn wake_interval(&self, _platform: Option<&str>) -> Duration {
        Duration::from_secs(interval_minutes_from_hours(self.check_interval_hours) * 60)
    }
}

const LEGACY_MACOS_SCHEDULE_LABELS: &[&str] =
    vault_build::CURRENT.identity().legacy_schedule_labels;

/// Where one scheduler operation sends its OS side effects.
///
/// Apply, remove and status resolve this once and pass it down, so every OS
/// touchpoint in one operation goes to the same place. See `crate::sandbox`
/// for why the sandbox exists.
#[derive(Debug, Clone)]
pub(super) enum SchedulerHost {
    /// The real `schtasks`. Under `cfg(test)`, a stand-in that runs nothing and
    /// reports failure, so in-crate tests never reach the real scheduler.
    Native,
    /// Files under the debug sandbox directory; no process is spawned.
    Sandbox(PathBuf),
}

impl SchedulerHost {
    /// Picks the sandbox when it is on, otherwise the real Task Scheduler, which a
    /// debug run with a moved project root is not allowed to reach
    /// (see `crate::sandbox::ensure_native_os_allowed`).
    fn resolve() -> Result<Self> {
        if let Some(dir) = crate::sandbox::sandbox_dir() {
            return Ok(Self::Sandbox(dir));
        }
        crate::sandbox::ensure_native_os_allowed("Task Scheduler")?;
        Ok(Self::Native)
    }
}

#[cfg(test)]
thread_local! {
    /// Calls that reached the native scheduler layer on this thread.
    static NATIVE_CALLS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// Records that a native scheduler call happened, so sandbox tests can assert none did.
pub(super) fn count_native_call() {
    #[cfg(test)]
    NATIVE_CALLS.with(|calls| calls.set(calls.get() + 1));
}

#[cfg(test)]
pub(super) fn native_call_count() -> usize {
    NATIVE_CALLS.with(std::cell::Cell::get)
}

/// Builds a preview-only Windows Task Scheduler plan for the requested parameters.
///
/// The platform argument is retained for wire compatibility; this build only
/// targets Windows.
pub fn preview_schedule(
    _platform: Option<&str>,
    executable_path: &Path,
    paths: &ProjectPaths,
    params: &ScheduleParameters,
) -> Result<SchedulePlan> {
    let label = schedule_label();
    validate_schedule_label(&label)?;
    let worker_executable = scheduled_worker_executable(executable_path)?;
    let dedicated_worker = is_dedicated_worker(&worker_executable);
    let mut worker_args = vec![worker_executable.display().to_string()];
    if !dedicated_worker {
        worker_args.push("--worker".to_string());
    }
    worker_args.extend(["backup".to_string(), "--due-only".to_string()]);
    let log_dir = paths.artifact_path(vault_layout::ArtifactId::ScheduleLogs);
    let _ = fs::create_dir_all(&log_dir);
    let _ = &worker_args;
    windows::windows_schedule_plan(&label, &worker_executable, &worker_args, params)
}

fn scheduled_worker_executable(desktop_executable: &Path) -> Result<PathBuf> {
    if is_dedicated_worker(desktop_executable) {
        return Ok(desktop_executable.to_path_buf());
    }
    let extension = desktop_executable.extension().and_then(|value| value.to_str());
    let candidate_name = if extension.is_some_and(|value| value.eq_ignore_ascii_case("exe")) {
        "pathkeep-worker.exe"
    } else {
        "pathkeep-worker"
    };
    let candidate = desktop_executable.with_file_name(candidate_name);
    if candidate.is_file() {
        return Ok(candidate);
    }
    if !cfg!(debug_assertions) && desktop_executable.is_file() {
        anyhow::bail!(
            "the installed PathKeep application is missing its scheduled-backup worker sidecar: {}",
            candidate.display()
        );
    }
    // Developer and legacy CLI builds do not necessarily stage the sidecar
    // beside the desktop executable. Keep their explicit worker mode.
    Ok(desktop_executable.to_path_buf())
}

fn is_dedicated_worker(path: &Path) -> bool {
    path.file_stem().and_then(|value| value.to_str()) == Some("pathkeep-worker")
}

fn validate_schedule_label(label: &str) -> Result<()> {
    let production = vault_build::BuildClass::Distribution.identity();
    let reserved =
        label.trim_start_matches(['\\', '/']).eq_ignore_ascii_case(production.schedule_label)
            || production.legacy_schedule_labels.iter().any(|old| label.eq_ignore_ascii_case(old));
    if !vault_build::CURRENT.is_distribution()
        && crate::sandbox::sandbox_dir().is_none()
        && reserved
    {
        return schedule_identity_error();
    }
    Ok(())
}

/// A saved production plan must not become authority to change another installation.
fn validate_schedule_identity(plan: &SchedulePlan) -> Result<()> {
    if vault_build::CURRENT.is_distribution() {
        return Ok(());
    }
    let label = schedule_label();
    validate_schedule_label(&label)?;
    if plan.label == label {
        return Ok(());
    }
    schedule_identity_error()
}

fn schedule_identity_error() -> Result<()> {
    anyhow::bail!(
        "schedule-identity-mismatch: This development build cannot change another PathKeep installation's backup schedule. Preview the schedule again."
    )
}

/// Applies a previously previewed Windows Task Scheduler plan.
pub fn apply_schedule(plan: &SchedulePlan, paths: &ProjectPaths) -> Result<ApplyResult> {
    validate_schedule_identity(plan)?;
    if plan.platform != "windows" {
        return Ok(unsupported_action(plan, "Apply"));
    }
    windows::apply_windows_schedule(&SchedulerHost::resolve()?, plan, paths)
}

/// Removes a previously applied Windows Task Scheduler plan.
pub fn remove_schedule(plan: &SchedulePlan, paths: &ProjectPaths) -> Result<ApplyResult> {
    validate_schedule_identity(plan)?;
    if plan.platform != "windows" {
        return Ok(unsupported_action(plan, "Remove"));
    }
    windows::remove_windows_schedule(&SchedulerHost::resolve()?, plan, paths)
}

/// Repairs user-confirmed scheduler problems that PathKeep knows how to fix.
pub fn repair_schedule(plan: &SchedulePlan, _paths: &ProjectPaths) -> Result<ApplyResult> {
    validate_schedule_identity(plan)?;
    let _host = SchedulerHost::resolve()?;
    Ok(unsupported_action(plan, "Repair"))
}

/// Reports install/due-state information for the Windows Task Scheduler plan.
pub fn schedule_status(
    platform: Option<&str>,
    executable_path: &Path,
    paths: &ProjectPaths,
    params: &ScheduleParameters,
) -> Result<ScheduleStatus> {
    let plan = preview_schedule(platform, executable_path, paths, params)?;
    let status = ScheduleStatus {
        platform: plan.platform.clone(),
        label: plan.label.clone(),
        due_after_hours: params.due_after_hours,
        check_interval_hours: params.check_interval_hours,
        apply_supported: plan.apply_supported,
        install_state: "not-installed".to_string(),
        manual_step_details: plan.manual_step_details.clone(),
        manual_steps: plan.manual_steps.clone(),
        audit_path: audit::latest_schedule_audit_path(paths),
        last_action: audit::latest_schedule_action(paths),
        checked_at: Some(Utc::now().to_rfc3339()),
        ..ScheduleStatus::default()
    };

    windows::windows_schedule_status(&SchedulerHost::resolve()?, &plan, status)
}

fn unsupported_action(plan: &SchedulePlan, action: &str) -> ApplyResult {
    ApplyResult {
        applied: false,
        platform: plan.platform.clone(),
        files: Vec::new(),
        audit_path: None,
        message: format!(
            "{action} is only implemented on Windows in v1. Use the Manual steps on this platform."
        ),
        step_results: Vec::new(),
    }
}

pub(super) fn ensure_parent_dir(path: &Path) -> Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    Ok(())
}

pub(super) fn interval_minutes_from_hours(hours: f64) -> u64 {
    let minutes = (hours * 60.0).round();
    if minutes.is_finite() && minutes >= 1.0 && minutes <= u64::MAX as f64 {
        minutes as u64
    } else {
        1
    }
}

pub(super) fn format_interval_label(minutes: u64) -> String {
    if minutes % 60 == 0 {
        let hours = minutes / 60;
        if hours == 1 { "1 hour".to_string() } else { format!("{hours} hours") }
    } else if minutes == 1 {
        "1 minute".to_string()
    } else {
        format!("{minutes} minutes")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::{
        TEST_SCHEDULE_LABEL_ENV, TEST_WINDOWS_USER_ID_ENV, env_lock, restore_env_var,
    };
    use tempfile::tempdir;

    fn sample_paths(root: &Path) -> ProjectPaths {
        vault_core::config::project_paths_with_root(root)
    }

    #[test]
    fn preview_schedule_builds_windows_task_scheduler_xml() {
        let _guard = env_lock().lock().expect("env lock");
        let original_schedule_label = std::env::var_os(TEST_SCHEDULE_LABEL_ENV);
        unsafe {
            std::env::set_var(TEST_SCHEDULE_LABEL_ENV, "com.yi-ting.pathkeep.tests");
        }

        let dir = tempdir().expect("tempdir");
        let paths = sample_paths(dir.path());
        let params = ScheduleParameters { due_after_hours: 72.0, check_interval_hours: 6.0 };
        let windows = preview_schedule(Some("windows"), Path::new("C:/chb.exe"), &paths, &params)
            .expect("windows");

        restore_env_var(TEST_SCHEDULE_LABEL_ENV, original_schedule_label.as_deref());

        assert_eq!(windows.platform, "windows");
        assert!(!windows.generated_files.is_empty());
        assert!(windows.apply_supported);
        assert!(windows.generated_files[0].contents.starts_with("<Task"));
        assert!(!windows.generated_files[0].contents.contains("<?xml"));
        assert!(!windows.generated_files[0].contents.contains("encoding="));
    }

    #[test]
    fn windows_schedule_xml_scopes_logon_trigger_and_principal_to_current_user() {
        let _guard = env_lock().lock().expect("env lock");
        let original_schedule_label = std::env::var_os(TEST_SCHEDULE_LABEL_ENV);
        let original_windows_user_id = std::env::var_os(TEST_WINDOWS_USER_ID_ENV);
        unsafe {
            std::env::set_var(TEST_SCHEDULE_LABEL_ENV, "com.yi-ting.pathkeep.tests");
            std::env::set_var(TEST_WINDOWS_USER_ID_ENV, "PATHKEEPTEST\\backup-user");
        }

        let dir = tempdir().expect("tempdir");
        let paths = sample_paths(dir.path());
        let params = ScheduleParameters { due_after_hours: 72.0, check_interval_hours: 6.0 };
        let windows = preview_schedule(
            Some("windows"),
            Path::new("C:/PathKeep/pathkeep.exe"),
            &paths,
            &params,
        )
        .expect("windows");

        restore_env_var(TEST_SCHEDULE_LABEL_ENV, original_schedule_label.as_deref());
        restore_env_var(TEST_WINDOWS_USER_ID_ENV, original_windows_user_id.as_deref());

        let xml = &windows.generated_files[0].contents;
        assert!(xml.contains("<LogonTrigger>\n      <UserId>PATHKEEPTEST\\backup-user</UserId>"));
        assert!(xml.contains(
            "<Principal id=\"Author\">\n      <UserId>PATHKEEPTEST\\backup-user</UserId>"
        ));
        assert!(xml.contains("<LogonType>InteractiveToken</LogonType>"));
        assert!(xml.contains("<RunLevel>LeastPrivilege</RunLevel>"));
        for setting in ["DisallowStartIfOnBatteries", "StopIfGoingOnBatteries"] {
            assert!(xml.contains(&format!("<{setting}>false</{setting}>")), "{setting}");
        }
        assert!(!xml.contains("<LogonTrigger />"));
        assert!(!xml.contains("encoding="));
    }
}
