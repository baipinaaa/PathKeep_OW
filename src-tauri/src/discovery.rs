use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use crate::models::DiscoveredSource;

/// Find browser history databases for common Windows browsers.
pub fn discover_sources() -> Vec<DiscoveredSource> {
    let mut sources = Vec::new();

    if let Some(local_app_data) = env::var_os("LOCALAPPDATA") {
        let base = PathBuf::from(local_app_data);
        let chromium_roots = [
            ("Chrome", base.join("Google").join("Chrome").join("User Data")),
            ("Edge", base.join("Microsoft").join("Edge").join("User Data")),
            (
                "Brave",
                base.join("BraveSoftware")
                    .join("Brave-Browser")
                    .join("User Data"),
            ),
            ("Chromium", base.join("Chromium").join("User Data")),
            ("Vivaldi", base.join("Vivaldi").join("User Data")),
        ];

        for (browser, user_data_dir) in chromium_roots {
            collect_chromium_profiles(browser, &user_data_dir, &mut sources);
        }
    }

    if let Some(roaming_app_data) = env::var_os("APPDATA") {
        let firefox_profiles = PathBuf::from(roaming_app_data)
            .join("Mozilla")
            .join("Firefox")
            .join("Profiles");
        collect_firefox_profiles(&firefox_profiles, &mut sources);
    }

    sources.sort_by(|a, b| {
        a.browser
            .to_lowercase()
            .cmp(&b.browser.to_lowercase())
            .then_with(|| a.profile.to_lowercase().cmp(&b.profile.to_lowercase()))
    });
    sources.dedup_by(|a, b| a.id == b.id);
    sources
}

fn collect_chromium_profiles(browser: &str, user_data_dir: &Path, out: &mut Vec<DiscoveredSource>) {
    let Ok(entries) = fs::read_dir(user_data_dir) else {
        return;
    };

    for entry in entries.flatten() {
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if !file_type.is_dir() {
            continue;
        }

        let profile_dir = entry.path();
        let profile_name = entry.file_name().to_string_lossy().into_owned();
        if profile_name == "System Profile" || profile_name == "Guest Profile" {
            continue;
        }

        let history_path = profile_dir.join("History");
        if is_non_empty_file(&history_path) {
            out.push(make_source(browser, &profile_name, history_path));
        }
    }
}

fn collect_firefox_profiles(profiles_dir: &Path, out: &mut Vec<DiscoveredSource>) {
    let Ok(entries) = fs::read_dir(profiles_dir) else {
        return;
    };

    for entry in entries.flatten() {
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if !file_type.is_dir() {
            continue;
        }

        let profile_dir = entry.path();
        let profile_name = entry.file_name().to_string_lossy().into_owned();
        let places_path = profile_dir.join("places.sqlite");
        if is_non_empty_file(&places_path) {
            out.push(make_source("Firefox", &profile_name, places_path));
        }
    }
}

fn is_non_empty_file(path: &Path) -> bool {
    fs::metadata(path)
        .map(|metadata| metadata.is_file() && metadata.len() > 0)
        .unwrap_or(false)
}

fn make_source(browser: &str, profile: &str, db_path: PathBuf) -> DiscoveredSource {
    let db_path = db_path.to_string_lossy().into_owned();
    DiscoveredSource {
        id: db_path.clone(),
        browser: browser.to_string(),
        profile: profile.to_string(),
        db_path,
    }
}
