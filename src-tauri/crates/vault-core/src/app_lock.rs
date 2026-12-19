//! App Lock session-boundary domain.
//!
//! App Lock is a UI/session privacy feature, not the same thing as archive
//! encryption. This module owns that distinction by managing lock state,
//! passcode hashes, and the rules for when the UI
//! must refuse archive access until the session is unlocked again.

use crate::{
    config::{ProjectPaths, ensure_paths, save_config},
    models::{
        AppConfig, AppLockStatus, SetAppLockPasscodeRequest, UnlockAppSessionRequest,
    },
    utils::now_rfc3339,
};
use anyhow::{Context, Result, anyhow, bail};
use getrandom::fill as fill_random;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{fs, path::PathBuf};

const PASSCODE_MIN_LENGTH: usize = 4;
const PASSCODE_ROUNDS: usize = 120_000;

#[derive(Debug, Clone, Serialize, Deserialize, Default, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AppLockStateRecord {
    locked: bool,
    lock_reason: Option<String>,
    locked_at: Option<String>,
    last_unlocked_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AppLockSecretRecord {
    salt_hex: String,
    hash_hex: String,
    recovery_hint: Option<String>,
}

fn app_lock_state_path(paths: &ProjectPaths) -> PathBuf {
    paths.artifact_path(vault_layout::ArtifactId::AppLockState)
}

fn app_lock_secret_path(paths: &ProjectPaths) -> PathBuf {
    paths.artifact_path(vault_layout::ArtifactId::AppLockPasscode)
}

fn load_app_lock_state(paths: &ProjectPaths, config: &AppConfig) -> Result<AppLockStateRecord> {
    if !config.app_lock.enabled {
        return Ok(AppLockStateRecord::default());
    }

    let path = app_lock_state_path(paths);
    if !path.exists() {
        return Ok(AppLockStateRecord::default());
    }

    let content =
        fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;
    serde_json::from_str(&content).context("parsing app lock session state")
}

fn save_app_lock_state(paths: &ProjectPaths, state: &AppLockStateRecord) -> Result<()> {
    ensure_paths(paths)?;
    let path = app_lock_state_path(paths);
    let content = serde_json::to_string_pretty(state)?;
    fs::write(&path, content).with_context(|| format!("writing {}", path.display()))?;
    Ok(())
}

fn clear_app_lock_state(paths: &ProjectPaths) -> Result<()> {
    let path = app_lock_state_path(paths);
    if path.exists() {
        vault_fs::remove_file(&path).with_context(|| format!("removing {}", path.display()))?;
    }
    Ok(())
}

fn load_app_lock_secret(paths: &ProjectPaths) -> Result<Option<AppLockSecretRecord>> {
    let path = app_lock_secret_path(paths);
    if !path.exists() {
        return Ok(None);
    }

    let content =
        fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;
    serde_json::from_str(&content).context("parsing app lock secret").map(Some)
}

fn save_app_lock_secret(paths: &ProjectPaths, secret: &AppLockSecretRecord) -> Result<()> {
    ensure_paths(paths)?;
    let path = app_lock_secret_path(paths);
    let content = serde_json::to_string_pretty(secret)?;
    fs::write(&path, content).with_context(|| format!("writing {}", path.display()))?;
    Ok(())
}

fn clear_app_lock_secret(paths: &ProjectPaths) -> Result<()> {
    let path = app_lock_secret_path(paths);
    if path.exists() {
        vault_fs::remove_file(&path).with_context(|| format!("removing {}", path.display()))?;
    }
    Ok(())
}

/// Validates App Lock settings before they are saved.
pub fn validate_app_lock_config(paths: &ProjectPaths, config: &AppConfig) -> Result<()> {
    validate_app_lock(paths, config)
}

/// Validates a config about to replace `previous`.
pub fn validate_app_lock_change(
    paths: &ProjectPaths,
    _previous: &AppConfig,
    next: &AppConfig,
) -> Result<()> {
    validate_app_lock(paths, next)
}

fn validate_app_lock(paths: &ProjectPaths, config: &AppConfig) -> Result<()> {
    if !config.app_lock.enabled {
        return Ok(());
    }

    if !config.app_lock.passcode_enabled {
        bail!("Enable a passcode before turning on App Lock.");
    }

    if config.app_lock.passcode_enabled && load_app_lock_secret(paths)?.is_none() {
        bail!("Set an app lock passcode before turning on App Lock.");
    }

    Ok(())
}

/// Returns the shell-facing App Lock status.
pub fn app_lock_status(paths: &ProjectPaths, config: &AppConfig) -> Result<AppLockStatus> {
    let state = load_app_lock_state(paths, config)?;
    let mut warnings = Vec::new();
    let mut degradation_notes = vec![
        "App Lock only protects the PathKeep UI session. Archive encryption still protects data at rest."
            .to_string(),
    ];
    let mut degradation_note_codes = vec![crate::models::APP_LOCK_NOTE_UI_SESSION_ONLY.to_string()];
    if config.app_lock.enabled
        && config.app_lock.passcode_enabled
        && !config.app_lock.passcode_configured
    {
        warnings.push(
            "Set an app lock passcode before relying on session lock on this device.".to_string(),
        );
    }

    Ok(AppLockStatus {
        enabled: config.app_lock.enabled,
        locked: config.app_lock.enabled && state.locked,
        idle_timeout_minutes: config.app_lock.idle_timeout_minutes,
        passcode_enabled: config.app_lock.passcode_enabled,
        passcode_configured: config.app_lock.passcode_configured,
        config_path: paths.config_path.display().to_string(),
        lock_reason: state.lock_reason,
        locked_at: state.locked_at,
        last_unlocked_at: state.last_unlocked_at,
        recovery_hint: config.app_lock.recovery_hint.clone(),
        warnings,
        degradation_notes,
        degradation_note_codes,
    })
}

fn normalize_hint(value: Option<String>) -> Option<String> {
    value.and_then(|hint| {
        let trimmed = hint.trim();
        if trimmed.is_empty() { None } else { Some(trimmed.to_string()) }
    })
}

fn random_salt_hex() -> Result<String> {
    let mut bytes = [0u8; 16];
    fill_random(&mut bytes).map_err(|error| anyhow!("generating app lock salt: {error}"))?;
    Ok(hex::encode(bytes))
}

fn derive_passcode_hash(passcode: &str, salt_hex: &str) -> Result<String> {
    let salt = hex::decode(salt_hex).context("decoding app lock salt")?;
    let mut digest = {
        let mut hasher = Sha256::new();
        hasher.update(&salt);
        hasher.update(passcode.as_bytes());
        hasher.finalize().to_vec()
    };

    for _ in 1..PASSCODE_ROUNDS {
        let mut hasher = Sha256::new();
        hasher.update(&salt);
        hasher.update(&digest);
        hasher.update(passcode.as_bytes());
        digest = hasher.finalize().to_vec();
    }

    Ok(hex::encode(digest))
}

/// Constant-time comparison of two ASCII hex strings produced by
/// `derive_passcode_hash`. The standard `String` `PartialEq` short-circuits
/// at the first differing byte, leaking the correct-prefix length of the
/// stored hash through per-call latency to any local attacker who can time
/// `unlock_app_session` invocations. Both derived and stored hashes are
/// fixed-length SHA-256 hex (64 chars), so the length check below is a
/// constant-cost early bail that exposes nothing.
///
/// Implementation: walks all bytes regardless of mismatch, accumulating
/// XOR differences into a single byte. The compiler is not guaranteed to
/// keep this branch-free in every optimisation pass, but the XOR-fold
/// pattern is what `subtle::ConstantTimeEq` and `constant_time_eq` use
/// internally and is widely accepted as adequate against local-timing
/// attackers (the threat model for a local-only desktop app).
fn constant_time_hex_eq(a: &str, b: &str) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut accumulator: u8 = 0;
    for (x, y) in a.bytes().zip(b.bytes()) {
        accumulator |= x ^ y;
    }
    accumulator == 0
}

/// Hydrates transient App Lock config fields from persisted secret/state files.
pub fn hydrate_app_lock_config(paths: &ProjectPaths, config: &mut AppConfig) -> Result<()> {
    config.app_lock.idle_timeout_minutes = config.app_lock.idle_timeout_minutes.clamp(1, 60);
    let secret = load_app_lock_secret(paths)?;
    config.app_lock.passcode_configured = secret.is_some();
    config.app_lock.recovery_hint = secret.and_then(|value| normalize_hint(value.recovery_hint));
    Ok(())
}

/// Initializes the session state used by App Lock when the app starts.
pub fn initialize_app_lock_session(paths: &ProjectPaths, config: &AppConfig) -> Result<()> {
    if !config.app_lock.enabled {
        clear_app_lock_state(paths)?;
        return Ok(());
    }

    save_app_lock_state(
        paths,
        &AppLockStateRecord {
            locked: true,
            lock_reason: Some("startup".to_string()),
            locked_at: Some(now_rfc3339()),
            last_unlocked_at: None,
        },
    )
}

/// Returns an error when the current App Lock session is still locked.
pub fn ensure_app_lock_unlocked(paths: &ProjectPaths, config: &AppConfig) -> Result<()> {
    let status = app_lock_status(paths, config)?;
    if status.locked {
        bail!("PathKeep is currently locked. Unlock the app before requesting archive data.");
    }
    Ok(())
}

/// Locks the current App Lock session and returns the updated status.
pub fn lock_app_session(
    paths: &ProjectPaths,
    config: &AppConfig,
    reason: Option<&str>,
) -> Result<AppLockStatus> {
    if !config.app_lock.enabled {
        return app_lock_status(paths, config);
    }

    save_app_lock_state(
        paths,
        &AppLockStateRecord {
            locked: true,
            lock_reason: Some(reason.unwrap_or("manual").to_string()),
            locked_at: Some(now_rfc3339()),
            last_unlocked_at: load_app_lock_state(paths, config)?.last_unlocked_at,
        },
    )?;
    app_lock_status(paths, config)
}

/// Unlocks the session with the app lock passcode.
pub fn unlock_app_session(
    paths: &ProjectPaths,
    config: &AppConfig,
    request: &UnlockAppSessionRequest,
) -> Result<AppLockStatus> {
    if !config.app_lock.enabled {
        return app_lock_status(paths, config);
    }

    if config.app_lock.passcode_enabled {
        let passcode = request
            .passcode
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .context("Enter the app lock passcode before unlocking PathKeep.")?;
        let secret = load_app_lock_secret(paths)?
            .context("Set an app lock passcode in Settings before unlocking with a passcode.")?;
        let derived = derive_passcode_hash(passcode, &secret.salt_hex)?;
        if !constant_time_hex_eq(&derived, &secret.hash_hex) {
            bail!("The app lock passcode did not match.");
        }
    } else {
        bail!("PathKeep cannot unlock without an enabled app lock credential.");
    }

    let previous = load_app_lock_state(paths, config)?;
    save_app_lock_state(
        paths,
        &AppLockStateRecord {
            locked: false,
            lock_reason: None,
            locked_at: previous.locked_at,
            last_unlocked_at: Some(now_rfc3339()),
        },
    )?;
    app_lock_status(paths, config)
}

/// Stores a new App Lock passcode and returns the updated status. `config` is the control the
/// caller read after taking `gate`.
pub fn set_app_lock_passcode(
    gate: &crate::ControlGate,
    config: &mut AppConfig,
    request: &SetAppLockPasscodeRequest,
) -> Result<AppLockStatus> {
    let paths = gate.paths();
    let passcode = request.passcode.trim();
    if passcode.len() < PASSCODE_MIN_LENGTH {
        bail!("App lock passcodes must be at least 4 characters long.");
    }

    let salt_hex = random_salt_hex()?;
    let secret = AppLockSecretRecord {
        hash_hex: derive_passcode_hash(passcode, &salt_hex)?,
        salt_hex,
        recovery_hint: normalize_hint(request.recovery_hint.clone()),
    };
    save_app_lock_secret(paths, &secret)?;

    config.app_lock.passcode_configured = true;
    config.app_lock.recovery_hint = secret.recovery_hint.clone();
    save_config(gate, config)?;
    app_lock_status(paths, config)
}

/// Clears the App Lock passcode, disables App Lock, and returns the updated status. `config` is
/// the control the caller read after taking `gate`.
pub fn clear_app_lock_passcode(
    gate: &crate::ControlGate,
    config: &mut AppConfig,
) -> Result<AppLockStatus> {
    let paths = gate.paths();
    config.app_lock.enabled = false;
    config.app_lock.passcode_configured = false;
    config.app_lock.recovery_hint = None;
    save_config(gate, config)?;
    clear_app_lock_state(paths)?;
    clear_app_lock_secret(paths)?;
    app_lock_status(paths, config)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        config::{ProjectPaths, project_paths_with_root},
        models::AppLockConfig,
    };
    use tempfile::tempdir;

    fn temp_paths() -> ProjectPaths {
        let dir = tempdir().expect("tempdir");
        let root = dir.keep();
        project_paths_with_root(&root)
    }

    #[test]
    fn malformed_app_lock_files_fail_closed_until_passcode_is_cleared() {
        let paths = temp_paths();
        let mut config = AppConfig {
            initialized: true,
            app_lock: AppLockConfig {
                enabled: true,
                idle_timeout_minutes: 5,
                passcode_enabled: true,
                passcode_configured: false,
                recovery_hint: None,
            },
            ..AppConfig::default()
        };
        set_app_lock_passcode(
            &crate::ControlGate::acquire(&paths),
            &mut config,
            &SetAppLockPasscodeRequest {
                passcode: "2468".to_string(),
                recovery_hint: Some("desk drawer".to_string()),
            },
        )
        .expect("set passcode");
        hydrate_app_lock_config(&paths, &mut config).expect("hydrate configured passcode");
        initialize_app_lock_session(&paths, &config).expect("initialize lock");

        fs::write(app_lock_state_path(&paths), "{not valid session json").expect("corrupt state");
        let status_error =
            app_lock_status(&paths, &config).expect_err("malformed state must fail closed");
        assert!(status_error.to_string().contains("parsing app lock session state"));
        let unlock_error = unlock_app_session(
            &paths,
            &config,
            &UnlockAppSessionRequest { passcode: Some("2468".to_string()) },
        )
        .expect_err("malformed state must block unlock mutation");
        assert!(unlock_error.to_string().contains("parsing app lock session state"));

        fs::write(app_lock_secret_path(&paths), "{not valid secret json").expect("corrupt secret");
        let hydrate_error =
            hydrate_app_lock_config(&paths, &mut config).expect_err("malformed secret fails");
        assert!(hydrate_error.to_string().contains("parsing app lock secret"));

        let cleared = clear_app_lock_passcode(&crate::ControlGate::acquire(&paths), &mut config)
            .expect("clear recovers corrupt files");
        assert!(!cleared.enabled);
        assert!(!cleared.passcode_configured);
        assert!(!app_lock_state_path(&paths).exists());
        assert!(!app_lock_secret_path(&paths).exists());
    }

    #[test]
    fn constant_time_hex_eq_matches_string_equality_for_correct_and_wrong_hashes() {
        // Equal: same hex string of any length.
        assert!(constant_time_hex_eq(
            "deadbeefcafebabe1234567890abcdef",
            "deadbeefcafebabe1234567890abcdef",
        ));
        // Equal: full SHA-256 length.
        let full = "0".repeat(64);
        assert!(constant_time_hex_eq(&full, &full));

        // Unequal: same length, different bytes (the common case the timing
        // attack targets — std String `!=` short-circuits at byte 0; the
        // constant-time helper walks every byte to mask the difference).
        assert!(!constant_time_hex_eq(
            "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            "baaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
        ));
        // Unequal at the last byte — std `==` would walk the whole string
        // anyway, but the helper must also return false.
        assert!(!constant_time_hex_eq(
            "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
            "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaab",
        ));

        // Different lengths early-bail. This is safe because the stored
        // hash and the freshly-derived hash are both always 64 chars.
        assert!(!constant_time_hex_eq("abcd", "abcdef"));
        assert!(!constant_time_hex_eq("", "x"));
    }

    #[test]
    fn unlock_rejects_wrong_passcode_with_constant_time_hash_compare() {
        // End-to-end coverage: a passcode whose first hex byte differs from
        // the stored hash must be rejected. The constant-time path doesn't
        // short-circuit — equality is decided by an XOR-fold over every
        // byte — so this test is mainly behavioural: wrong passcode →
        // typed error. Timing is unobservable in a unit test, but a
        // regression that flips back to `!=` on String would still fail
        // here because the rejection contract is identical.
        let paths = temp_paths();
        let mut config = AppConfig {
            initialized: true,
            app_lock: AppLockConfig {
                enabled: false,
                idle_timeout_minutes: 10,
                passcode_enabled: true,
                passcode_configured: false,
                recovery_hint: None,
            },
            ..AppConfig::default()
        };
        set_app_lock_passcode(
            &crate::ControlGate::acquire(&paths),
            &mut config,
            &SetAppLockPasscodeRequest {
                passcode: "secret-passcode".to_string(),
                recovery_hint: None,
            },
        )
        .expect("set passcode");
        hydrate_app_lock_config(&paths, &mut config).expect("hydrate");
        // Enabling the lock is required before lock/unlock take effect —
        // `lock_app_session` and `unlock_app_session` both early-return when
        // `app_lock.enabled` is false, so without this the wrong-passcode
        // branch is never reached.
        config.app_lock.enabled = true;
        lock_app_session(&paths, &config, Some("manual")).expect("lock");

        let err = unlock_app_session(
            &paths,
            &config,
            &UnlockAppSessionRequest {
                passcode: Some("wrong-passcode".to_string()),
            },
        )
        .expect_err("wrong passcode rejected");
        assert!(err.to_string().contains("did not match"));

        // The correct passcode still unlocks — the constant-time path is a
        // drop-in replacement for the `!=` check, not a semantic change.
        unlock_app_session(
            &paths,
            &config,
            &UnlockAppSessionRequest {
                passcode: Some("secret-passcode".to_string()),
            },
        )
        .expect("correct passcode unlocks");
    }
}
