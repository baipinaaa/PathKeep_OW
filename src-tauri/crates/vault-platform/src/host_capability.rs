//! Tiny host-capability helpers shared by platform adapters.

/// Returns the normalized platform name used across PathKeep read models.
pub fn current_platform_name() -> String {
    "windows".to_string()
}

/// Whether this desktop session can show a menu bar / system tray icon.
pub fn menu_bar_icon_supported() -> bool {
    true
}
