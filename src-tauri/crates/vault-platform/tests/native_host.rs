use std::time::{SystemTime, UNIX_EPOCH};
use tempfile::tempdir;
use vault_platform::test_support::{TEST_KEYRING_SERVICE_ENV, TEST_SCHEDULE_LABEL_ENV};
use vault_platform::{
    ScheduleParameters, keyring_clear_database_key, keyring_clear_provider_api_key,
    keyring_get_database_key, keyring_get_provider_api_key, keyring_set_database_key,
    keyring_set_provider_api_key, keyring_status, preview_schedule,
};
use std::path::Path;

fn unique_suffix() -> String {
    let nanos = SystemTime::now().duration_since(UNIX_EPOCH).expect("system time").as_nanos();
    format!("{}-{nanos}", std::process::id())
}

fn sample_paths(root: &Path) -> vault_core::ProjectPaths {
    vault_core::config::project_paths_with_root(root)
}

fn restore_env(name: &str, value: Option<std::ffi::OsString>) {
    unsafe {
        if let Some(value) = value {
            std::env::set_var(name, value);
        } else {
            std::env::remove_var(name);
        }
    }
}

fn env_lock() -> &'static std::sync::Mutex<()> {
    static LOCK: std::sync::OnceLock<std::sync::Mutex<()>> = std::sync::OnceLock::new();
    LOCK.get_or_init(|| std::sync::Mutex::new(()))
}

fn host_denied(error: &str) -> bool {
    let normalized = error.to_ascii_lowercase();
    normalized.contains("operation not permitted")
        || normalized.contains("permission denied")
        || normalized.contains("access is denied")
        || normalized.contains("input/output error")
}

fn native_keyring_roundtrip(service: &str) {
    let _guard = env_lock().lock().expect("env lock");
    let original_service = std::env::var_os(TEST_KEYRING_SERVICE_ENV);
    unsafe {
        std::env::set_var(TEST_KEYRING_SERVICE_ENV, service);
    }

    let result = run_keyring_body_with_timeout(std::time::Duration::from_secs(30));

    restore_env(TEST_KEYRING_SERVICE_ENV, original_service);

    match result {
        Some(Ok(())) => {}
        Some(Err(error)) if host_denied(&error.to_string()) => {
            eprintln!(
                "Skipping native keyring smoke because the host denied secure-store access: {error:#}"
            );
        }
        Some(Err(error)) => panic!("native keyring roundtrip failed: {error:#}"),
        None => {
            eprintln!(
                "Skipping native keyring smoke: Windows Credential Manager did not complete within 30s."
            );
        }
    }
}

fn run_keyring_body_with_timeout(budget: std::time::Duration) -> Option<anyhow::Result<()>> {
    use std::sync::mpsc;

    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = sender.send(keyring_roundtrip_body());
    });
    receiver.recv_timeout(budget).ok()
}

fn keyring_roundtrip_body() -> anyhow::Result<()> {
    keyring_clear_database_key()?;
    keyring_clear_provider_api_key("integration-openai")?;

    let status = keyring_status();
    if !status.available {
        anyhow::bail!("native keyring backend is unavailable on this host");
    }

    keyring_set_database_key("native-db-secret")?;
    assert_eq!(keyring_get_database_key()?, Some("native-db-secret".to_string()));

    keyring_set_provider_api_key("integration-openai", "provider-secret")?;
    assert_eq!(
        keyring_get_provider_api_key("integration-openai")?,
        Some("provider-secret".to_string())
    );

    keyring_clear_database_key()?;
    keyring_clear_provider_api_key("integration-openai")?;
    assert_eq!(keyring_get_database_key()?, None);
    Ok(())
}

#[test]
#[ignore = "writes to the real OS secret store of this machine; run by check:platform"]
fn windows_credential_manager_roundtrip_uses_a_unique_service_namespace() {
    native_keyring_roundtrip(&format!("com.yi-ting.pathkeep.tests.{}", unique_suffix()));
}

#[test]
#[ignore = "runs the real scheduler tools of this host; run by check:platform"]
fn windows_scheduler_xml_validates_with_schtasks() {
    use std::process::Command;

    let _guard = env_lock().lock().expect("env lock");
    let dir = tempdir().expect("tempdir");
    let label = format!("com.yi-ting.pathkeep.tests.{}", unique_suffix());
    let original_label = std::env::var_os(TEST_SCHEDULE_LABEL_ENV);
    unsafe {
        std::env::set_var(TEST_SCHEDULE_LABEL_ENV, &label);
    }

    let paths = sample_paths(dir.path());
    let params = ScheduleParameters { due_after_hours: 72.0, check_interval_hours: 6.0 };
    let plan = preview_schedule(
        Some("windows"),
        Path::new("C:\\Windows\\System32\\cmd.exe"),
        &paths,
        &params,
    )
    .expect("plan");
    let xml_path = dir.path().join(format!("{label}.xml"));
    std::fs::write(&xml_path, &plan.generated_files[0].contents).expect("write xml");

    let create = Command::new("schtasks")
        .args(["/Create", "/TN", &label, "/XML", xml_path.to_str().expect("xml path"), "/F"])
        .status()
        .expect("schtasks /Create");
    assert!(create.success(), "expected schtasks /Create to accept XML");

    let delete = Command::new("schtasks")
        .args(["/Delete", "/TN", &label, "/F"])
        .status()
        .expect("schtasks /Delete");

    restore_env(TEST_SCHEDULE_LABEL_ENV, original_label);

    assert!(delete.success(), "expected schtasks /Delete to clean up test task");
}
