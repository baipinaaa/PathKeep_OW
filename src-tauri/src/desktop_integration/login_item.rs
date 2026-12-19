//! "Open at login": read and change what the OS has registered.
//!
//! Windows uses `tauri-plugin-autostart` (a `Run` registry value), registered in
//! `lib.rs` with [`LAUNCHED_AT_LOGIN_ARG`].
//!
//! ## Responsibilities
//! - Report and change whether PathKeep starts at login.
//!
//! ## Not responsible for
//! - What a login launch does (`window.rs`).

use anyhow::{Context, Result, anyhow};
use tauri::{AppHandle, Manager, Runtime, State};
use tauri_plugin_autostart::AutoLaunchManager;

pub(crate) const LAUNCHED_AT_LOGIN_ARG: &str = "--launched-at-login";

/// Whether PathKeep is registered to start at login.
pub(crate) fn enabled<R: Runtime>(app: &AppHandle<R>) -> Result<bool> {
    plugin(app)?.is_enabled().map_err(|error| anyhow!(error.to_string()))
}

/// Registers or unregisters PathKeep to start at login.
pub(crate) fn set_enabled<R: Runtime>(app: &AppHandle<R>, enabled: bool) -> Result<()> {
    let manager = plugin(app)?;
    let result = if enabled { manager.enable() } else { manager.disable() };
    result.map_err(|error| anyhow!(error.to_string()))
}

fn plugin<R: Runtime>(app: &AppHandle<R>) -> Result<State<'_, AutoLaunchManager>> {
    app.try_state::<AutoLaunchManager>().context("the autostart plugin is not registered")
}
