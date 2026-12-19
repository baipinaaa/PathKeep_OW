//! Shared classification markers for browser-access failures.
//!
//! ## Responsibilities
//! - Own the stable marker strings the front end keys on. The front end owns all
//!   localized, user-facing copy; the backend only ever emits these markers.
//!
//! ## Not responsible for
//! - Any user-facing / localized copy (the front end renders it from the marker).
//! - Logging or I/O — `vault-core` stays log-free; callers decide how to surface a
//!   result.

/// Marker: browser discovery failed. Surfaced (never hidden) so a real failure is
/// visible instead of masquerading as "you have no browsers installed".
pub const DISCOVERY_ISSUE_DISCOVERY_ERROR: &str = "discovery-error";

/// Marker: a specific history file exists but could not be read for a non-permission
/// reason (corrupt / locked / transient I/O).
pub const HISTORY_ISSUE_FILE_NOT_READABLE: &str = "history-file-not-readable";

/// Returns whether an error chain represents an OS permission denial rather than a
/// missing/corrupt/locked file.
pub fn is_permission_denied(error: &anyhow::Error) -> bool {
    error.chain().any(|cause| {
        cause
            .downcast_ref::<std::io::Error>()
            .is_some_and(|io| io.kind() == std::io::ErrorKind::PermissionDenied)
    })
}
