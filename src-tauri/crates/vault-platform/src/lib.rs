//! Native Windows platform adapters for PathKeep.
//!
//! This crate wraps OS-specific capabilities that the core domain depends on
//! but should not implement itself: browser discovery helpers, keyrings,
//! schedulers, launcher/file-manager integration, and display settings.

mod discovery;
mod host_capability;
mod keyring;
mod launcher;
mod locale;
mod power;
mod sandbox;
mod scheduler;
pub mod test_support;

/// Discovers browser profiles through the Windows platform adapter.
pub use discovery::{discover_browser_profiles, run_backup};
/// Returns the normalized platform name used in schedule and diagnostics UIs.
pub use host_capability::{current_platform_name, menu_bar_icon_supported};
/// Windows Credential Manager operations used for database keys and AI provider secrets.
pub use keyring::{
    keyring_clear_database_key, keyring_clear_provider_api_key, keyring_get_database_key,
    keyring_get_provider_api_key, keyring_set_database_key, keyring_set_provider_api_key,
    keyring_status, provider_api_key_saved,
};
/// Opens URLs and filesystem paths using the Windows shell.
pub use launcher::{
    open_external_url, open_path_in_file_manager, open_visited_file_url, reveal_file,
};
/// The OS's preferred UI languages and clock format.
pub use locale::{preferred_ui_languages, system_hour_cycle, uses_12_hour_clock};
/// When the computer last woke or started, for the schedule's health checks.
pub use power::awake_since;
/// Debug-only redirect of scheduler state into a directory.
pub use sandbox::{SANDBOX_DIR_ENV, sandbox_dir};
/// Preview/apply/remove Task Scheduler adapters.
pub use scheduler::{
    ScheduleParameters, apply_schedule, preview_schedule, remove_schedule, repair_schedule,
    schedule_status,
};
