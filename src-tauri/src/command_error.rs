//! Responsibilities: map backend failures to stable desktop error codes and recovery hints.
//! Not responsible for: performing recovery or translating frontend copy.
//! Failure modes: wrong-password codes changed, digest failures obscured or a published archive
//! reported as rolled back.
//!
//! Structured error envelope for the desktop command surface.
//!
//! `docs/architecture/module-boundary-map.md` requires the user-facing error
//! model to carry `error_code` / `action_hint` / `retry_hint` rather than a
//! bare string. This type is that envelope: `message` keeps the full `anyhow`
//! cause chain for diagnostics and bug reports, while `code` carries the
//! machine-readable classification the frontend uses for remediation flows
//! (the unlock gate) instead of sniffing message text — which historically
//! drifted into divergent frontend implementations.
//!
//! Classification lives here, on the backend side of the IPC boundary,
//! because this is the layer that owns the canonical marker strings the
//! backup/ingest/app-lock paths guarantee (`app_lock.rs` / `archive::schema`
//! for lock refusals).

use serde::Serialize;

/// Machine-readable code: the archive is encrypted or App Lock is engaged and
/// the operation needs an unlock first. The shell's unlock gate consumes this.
pub const ERROR_CODE_LOCK_REQUIRED: &str = "lock-required";

/// Machine-readable code: a request to change or remove archive encryption
/// came without the archive's current password.
pub const ERROR_CODE_ARCHIVE_PASSWORD_REQUIRED: &str = "archive-password-required";

/// Machine-readable code: the current archive password given to change or
/// remove encryption does not open the archive.
pub const ERROR_CODE_ARCHIVE_PASSWORD_WRONG: &str = "archive-password-wrong";

/// Action hint: the frontend should route the user through the unlock gate.
pub const ACTION_HINT_UNLOCK: &str = "unlock";

/// Retry hint: the failed operation is expected to succeed once the user has
/// completed the hinted action.
pub const RETRY_HINT_AFTER_ACTION: &str = "retry-after-action";

/// The affected archive member, for a separate path line and Reveal in Folder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AffectedFile {
    path: String,
    role: &'static str,
}

impl AffectedFile {
    fn new(path: &std::path::Path, role: vault_store::ArchiveFileRole) -> Self {
        use vault_store::ArchiveFileRole::*;
        Self {
            path: path.display().to_string(),
            role: match role {
                Browsing => "browsing",
                Evidence => "evidence",
                ReadModel => "readModel",
                HeldGeneration => "heldGeneration",
            },
        }
    }
}

/// The user-facing error envelope every desktop command returns on failure.
///
/// `message` is the full cause chain (`"top: cause: root"`); it is diagnostic
/// content, not translation input. `code` / `action_hint` / `retry_hint` are
/// the stable machine-readable fields the frontend keys behavior and i18n on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandError {
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub action_hint: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub retry_hint: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub affected_file: Option<Box<AffectedFile>>,
}

impl CommandError {
    #[cfg(any(not(test), feature = "devtools-bridge"))]
    pub(crate) fn recovery_only() -> Self {
        Self::classified(
            "archive-recovery-only: the archive is open for recovery commands only".into(),
        )
    }

    /// Wraps an infrastructure failure (thread-pool join, payload parse) that
    /// carries no user remediation — no code, hints, or classification.
    pub fn internal(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            code: None,
            action_hint: None,
            retry_hint: None,
            affected_file: None,
        }
    }

    #[cfg(any(not(test), feature = "devtools-bridge"))]
    pub(crate) fn invalid_request(error: impl std::fmt::Display) -> Self {
        Self { code: Some("invalid-request".into()), ..Self::internal(error.to_string()) }
    }

    /// Recover structured file identity before formatting the diagnostic chain for display.
    pub(crate) fn from_backend(error: &anyhow::Error) -> Self {
        use vault_store::Error;
        let mut envelope = Self::classified(format!("{error:#}"));
        if let Some(cause) = error.downcast_ref::<vault_core::AiRefusal>() {
            envelope.code = Some(cause.code().into());
            return envelope;
        }
        if let Some(member) = error.downcast_ref::<vault_core::maintenance::SnapshotMemberFailure>()
        {
            envelope.affected_file = Some(Box::new(AffectedFile::new(&member.path, member.role)));
            envelope.code = Some(member.code.into());
            envelope.retry_hint = Some(RETRY_HINT_AFTER_ACTION.into());
            return envelope;
        }
        for cause in error.chain().filter_map(|e| e.downcast_ref::<Error>()) {
            let (path, role, remediation) = match cause {
                Error::PreserveFile { path, role, .. } => {
                    (path, *role, Some(("conversation-preservation-failed", None)))
                }
                Error::WriteFile { path, role, .. } => {
                    (path, *role, Some(("archive-file-write-failed", None)))
                }
                Error::Open(f) | Error::RepairRequired(f) | Error::AccessUnavailable(f) => {
                    let path = match &f.cause {
                        // A companion or held handle carries its own more precise location.
                        Error::PreserveFile { .. } | Error::WriteFile { .. } => continue,
                        Error::MissingStore(path) | Error::ReplacedFile(path) => path,
                        _ => &f.path,
                    };
                    let remediation = match cause {
                        Error::RepairRequired(_) => Some((
                            "conversation-repair-required",
                            Some("preview_agent_history_repair"),
                        )),
                        Error::AccessUnavailable(_) => {
                            Some(("conversation-access-unavailable", Some("retry_agent_store")))
                        }
                        _ => None,
                    };
                    (path, f.role.into(), remediation)
                }
                _ => continue,
            };
            envelope.affected_file = Some(Box::new(AffectedFile::new(path, role)));
            if let Some((code, action)) = remediation {
                envelope.code = Some(code.into());
                envelope.action_hint = action.map(str::to_owned);
                envelope.retry_hint = Some(RETRY_HINT_AFTER_ACTION.into());
            }
            break;
        }
        envelope
    }

    /// Builds the envelope for a worker/core failure, classifying the message
    /// against the backend's canonical marker strings.
    pub fn classified(message: String) -> Self {
        let (code, action_hint) = classify_message(&message);
        let retry_hint = code.map(|_| RETRY_HINT_AFTER_ACTION.to_string());
        Self {
            message,
            code: code.map(str::to_string),
            action_hint: action_hint.map(str::to_string),
            retry_hint,
            affected_file: None,
        }
    }
}

/// Codes the backend writes as the first word of a failure (`code: detail`). The archive
/// refusals (`vault_core::admission::Reason`) are classified the same way, from their own list.
const CODED_FAILURES: &[&str] = &[
    "envelope-missing",
    "archive-password-wrong",
    "archive-busy",
    "keychain-key-missing",
    "invalid-keychain-key",
    "keychain-unavailable",
    "archive-password-required",
    "archive-open-panicked",
    "invalid-cursor",
    "invalid-page-size",
    "copy-digest-mismatch",
    "conversion-digest-mismatch",
    "snapshot-digest-mismatch",
    "encryption-mode-change-requires-rekey",
    "archive-installed-keychain-unavailable",
    "archive-conversion-required",
    "export-target-is-managed",
    "snapshot-folder-cross-device",
    "archive-current-password-required",
    "agent-history-key-required",
    "archive-schema-too-new",
    "archive-handoff-choice-required",
    "archive-handoff-cross-device",
    "archive-handoff-invalid",
    "archive-copy-protection-unavailable",
    "archive-control-recovery-unavailable",
    "archive-store-recovery-unavailable",
    "conversation-import-not-found",
    "archive-handoff-incomplete",
    "archive-handoff-destination-occupied",
    "archive-rollback-unsupported",
    "archive-wipe-confirmation-required",
    "snapshot-not-listed",
    "not-in-history",
    "backup-no-profiles",
    "archive-wipe-unfinished",
    "archive-wipe-stopped",
    "archive-operation-interrupted",
    "archive-recovery-required",
    "archive-recovery-only",
    "archive-wipe-rolled-back",
    "move-file-too-new",
    "archive-store-missing",
];

/// Maps a formatted error chain onto `(code, action_hint)` using the marker
/// strings the backend itself guarantees:
///
/// - `app_lock.rs` refusals say `"PathKeep is currently locked"`; encrypted
///   archives without a session key fail `"database key is required"`
///   (`archive::schema` / `source_evidence` / `intelligence_projection`).
/// - a rekey refused for a missing or wrong current archive password carries
///   the sentences exported by `vault-worker`'s `current_password` module.
///   Neither is lock-required: the archive is open; the person only has to
///   show they know its password.
/// - every other code is the first word of a failure (`code: detail`), listed in
///   [`CODED_FAILURES`] or an archive refusal's; when a chain holds several, the
///   first one names the failure.
fn classify_message(message: &str) -> (Option<&'static str>, Option<&'static str>) {
    if message.starts_with("conversation-access-unavailable:") {
        return (Some("conversation-access-unavailable"), Some("retry_agent_store"));
    }
    if message.starts_with("conversation-repair-required:") {
        return (Some("conversation-repair-required"), Some("preview_agent_history_repair"));
    }
    for code in [
        "conversation-preservation-failed",
        "archive-file-write-failed",
        "conversation-copy-no-verified-evidence",
        "conversation-copy-not-listed",
        "conversation-copy-incomplete",
        "conversation-copy-invalid-seal",
        "conversation-schema-too-new",
        "conversation-copy-duplicate-role",
        "conversation-copy-unsafe-path",
        "conversation-repair-preview-stale",
        "conversation-repair-healthy",
        "conversation-evidence-readable",
        "conversation-pair-unverified",
    ] {
        if message == code || message.strip_prefix(code).is_some_and(|rest| rest.starts_with(':')) {
            return (Some(code), None);
        }
    }
    let refusals = vault_core::admission::Reason::ALL.map(vault_core::admission::Reason::code);
    // The first code in the chain wins: the outermost context is what the operation concluded and
    // a code further in only its cause; a code inside a longer one (`keychain-unavailable` in
    // `archive-installed-keychain-unavailable`) starts after the longer one does.
    let first = CODED_FAILURES
        .iter()
        .chain(&refusals)
        .filter_map(|code| message.find(&format!("{code}:")).map(|at| (at, *code)))
        .min_by_key(|(at, _)| *at);
    if let Some((_, code)) = first {
        return (Some(code), None);
    }
    if message.contains("backup-already-running:") {
        return (Some("backup-already-running"), None);
    }

    if message.contains("database key is required")
        || message.contains("PathKeep is currently locked")
    {
        return (Some(ERROR_CODE_LOCK_REQUIRED), Some(ACTION_HINT_UNLOCK));
    }
    if message.contains(vault_worker::REKEY_CURRENT_PASSWORD_WRONG) {
        return (Some(ERROR_CODE_ARCHIVE_PASSWORD_WRONG), None);
    }
    if message.contains(vault_worker::REKEY_CURRENT_PASSWORD_REQUIRED) {
        return (Some(ERROR_CODE_ARCHIVE_PASSWORD_REQUIRED), None);
    }
    (None, None)
}

impl std::fmt::Display for CommandError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl std::error::Error for CommandError {}

impl From<String> for CommandError {
    fn from(message: String) -> Self {
        Self::classified(message)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_a_wrong_passcode_unclassified() {
        // A wrong passcode is a user input error, not an "unlock first"
        // refusal — classifying it would loop the unlock gate on itself.
        let wrong_passcode =
            CommandError::classified("The app lock passcode did not match.".to_string());
        assert_eq!(wrong_passcode.code, None);
        assert_eq!(wrong_passcode.action_hint, None);
    }

    /// Every reason an archive or a file is refused for reaches the window with its code,
    /// wherever in the cause chain the refusal sits, so the window can say it in the person's
    /// language instead of showing the English chain.
    #[test]
    fn every_refusal_reaches_the_window_with_its_code() {
        for reason in vault_core::admission::Reason::ALL {
            let message = format!("importing the file: {}: needs level 2", reason.code());
            assert_eq!(
                CommandError::classified(message).code.as_deref(),
                Some(reason.code()),
                "{reason:?}"
            );
        }
        for code in ["move-file-too-new", "archive-store-missing"] {
            let message = format!("checking the file: {code}: details");
            assert_eq!(CommandError::classified(message).code.as_deref(), Some(code));
        }
        assert_eq!(CommandError::classified("restoring: disk full".to_string()).code, None);
    }

    /// The first code in the chain is what the operation concluded; a code further in is only
    /// its cause, and a code inside a longer one is not that code.
    #[test]
    fn the_outermost_code_names_the_failure() {
        let wipe = "archive-wipe-unfinished: everything was moved out of the archive: \
                    clearing the keychain: keychain-unavailable: the keychain is locked";
        assert_eq!(
            CommandError::classified(wipe.to_string()).code.as_deref(),
            Some("archive-wipe-unfinished")
        );
        let installed = "archive-installed-keychain-unavailable: the new archive is in place";
        assert_eq!(
            CommandError::classified(installed.to_string()).code.as_deref(),
            Some("archive-installed-keychain-unavailable")
        );
    }
}
