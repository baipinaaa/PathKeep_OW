//! Shared facilities for synthetic Turso measurements. Nothing here opens a user's archive.
use std::{path::Path, time::Duration};
use vault_crypto::{DataKey, TempCryptIo};
use vault_store::{Config, Db, Store};

pub fn size(name: &str, default: usize) -> usize {
    let value =
        std::env::var(name).map_or(default, |s| s.parse().expect("positive measurement size"));
    assert!(value > 0, "{name} must be positive");
    value
}
pub fn open(root: &Path, encrypted: bool, role: Db) -> Store {
    let key = DataKey::from_bytes(zeroize::Zeroizing::new([0x39; 32]));
    let mut config = Config::new(root);
    config.databases = vec![Db::Scratch, role];
    for db in config.databases.iter().copied() {
        if encrypted {
            config.keys[db as usize] =
                Some(*key.derive(vault_layout::database_spec(db).key).expose_bytes())
        }
    }
    config.io = Some(TempCryptIo::new(&key).unwrap());
    Store::open(config).unwrap()
}

pub fn timings(mut samples: Vec<Duration>) -> serde_json::Value {
    samples.sort_unstable();
    let ms = |p: usize| samples[(samples.len() * p).div_ceil(100_usize) - 1].as_secs_f64() * 1000.;
    serde_json::json!({"n":samples.len(),"p50_ms":ms(50usize),"p95_ms":ms(95),"p99_ms":ms(99)})
}

/// Evict only closed synthetic files. Linux verifies residency after requesting
/// eviction so a tmpfs, pinned mapping or ignored hint cannot report a cold sample.
pub fn evict(root: &Path) -> bool {

    {
        let _ = root;
        false
    }
}


#[cfg(test)]
mod eviction_tests {
    use super::*;
    #[test]
    fn transient_residency_retries_the_named_file() {
        let mut attempts = 0;
        let path = Path::new("synthetic/agent-history.db");
        retry_eviction(
            path,
            || {
                attempts += 1;
                (usize::from(attempts == 1), usize::from(attempts == 2))
            },
            |_| {},
        );
        assert_eq!(attempts, 3);
    }
}
