//! Locate supported browser installations on Windows for snapshot, backup and Doctor.
//! Parsing and profile identity belong to vault-core.

use anyhow::Result;
use std::path::Path;
use vault_core::chrome::{BrowserRoots, DiscoveredProfiles, browser_keys};

/// Resolve the current host only when a caller needs a discovery observation.
pub fn discover_browser_profiles(vault: Option<&vault_core::Vault>) -> Result<DiscoveredProfiles> {
    let roots = windows_roots(
        std::env::var_os("LOCALAPPDATA").as_deref().map(Path::new),
        std::env::var_os("APPDATA").as_deref().map(Path::new),
    )?;
    vault_core::discover_profiles(vault, roots.with_overrides())
}

/// Run a manual or due-only backup with the same resolver used for source selection.
pub fn run_backup(
    vault: &vault_core::Vault,
    interval: Option<std::time::Duration>,
) -> Result<vault_core::BackupReport> {
    vault_core::run_backup_with_progress(
        vault,
        interval,
        || discover_browser_profiles(Some(vault)),
        |_| {},
    )
}

fn windows_roots(local: Option<&Path>, roaming: Option<&Path>) -> Result<BrowserRoots> {
    anyhow::ensure!(local.is_some() || roaming.is_some(), "reading LOCALAPPDATA or APPDATA");
    let mut roots = BrowserRoots::default();
    for key in browser_keys() {
        for relative in relative_paths(key) {
            for (tag, base) in [("local", local), ("roaming", roaming)] {
                if let Some(base) = base {
                    roots.add(key, tag, base.join(relative));
                }
            }
        }
    }
    if let Some(local) = local {
        let package = local.join("Packages/Mozilla.Firefox_n80bbvh6b1yt2");
        roots.add("firefox", "msix", package.join("LocalCache/Roaming/Mozilla/Firefox/Profiles"));
    }
    Ok(roots)
}

fn relative_paths(browser_key: &str) -> Vec<&'static str> {
    match browser_key {
        "chrome" => vec!["Google/Chrome/User Data"],
        "chromium" => vec!["Chromium/User Data"],
        "edge" => vec!["Microsoft/Edge/User Data"],
        "edge-dev" => vec!["Microsoft/Edge Dev/User Data"],
        "brave" => vec!["BraveSoftware/Brave-Browser/User Data"],
        "vivaldi" => vec!["Vivaldi/User Data"],
        "arc" => vec![
            "Packages/TheBrowserCompany.Arc_ttt1ap7aakyb4/LocalCache/Local/Arc/User Data",
        ],
        "opera" => vec!["Opera Software/Opera Stable"],
        "opera-gx" => vec!["Opera Software/Opera GX Stable"],
        "firefox" => vec!["Mozilla/Firefox/Profiles"],
        "librewolf" => vec!["librewolf/Profiles"],
        "floorp" => vec!["Floorp/Profiles"],
        "waterfox" => vec!["Waterfox/Profiles"],
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_two_browsers_share_a_default_profile_root() {
        // A shared root would archive one profile under several browser names. Compare paths
        // case-insensitively for Windows.
        let mut seen = std::collections::BTreeMap::new();
        for key in browser_keys() {
            for path in relative_paths(key) {
                if let Some(other) = seen.insert(path.to_ascii_lowercase(), key) {
                    panic!("{key} and {other} share the profile root {path}");
                }
            }
        }
    }

    #[test]
    fn platform_roots_keep_msix_registration_beside_its_profiles_directory() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir
            .path()
            .join("Packages/Mozilla.Firefox_n80bbvh6b1yt2/LocalCache/Roaming/Mozilla/Firefox");
        std::fs::create_dir_all(root.join("Profiles/work")).unwrap();
        std::fs::write(root.join("Profiles/work/places.sqlite"), []).unwrap();
        std::fs::write(
            root.join("profiles.ini"),
            "[Profile0]\nName=Work\nIsRelative=1\nPath=Profiles/work\n",
        )
        .unwrap();
        let found =
            vault_core::discover_profiles(None, windows_roots(Some(dir.path()), None).unwrap())
                .unwrap();
        assert_eq!(found.profiles.len(), 1);
        assert_eq!(found.profiles[0].profile_name, "Work");
    }
}
