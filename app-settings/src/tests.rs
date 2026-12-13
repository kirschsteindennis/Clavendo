use super::*;
use std::path::PathBuf;
use tempfile::tempdir;

fn store_in_tempdir() -> (tempfile::TempDir, SettingsStore) {
    let dir = tempdir().unwrap();
    let store = SettingsStore::new(dir.path().join("sub").join("settings.toml"));
    (dir, store)
}

#[test]
fn missing_file_gives_defaults() {
    let (_dir, store) = store_in_tempdir();
    assert_eq!(store.load().unwrap(), Settings::default());
}

#[test]
fn roundtrip_works() {
    let (_dir, store) = store_in_tempdir();
    let settings = Settings {
        vault_path: Some(PathBuf::from("/tmp/mein-tresor.rpwm")),
        auto_lock_minutes: 10,
        clipboard_clear_seconds: 45,
        theme: Theme::Dark,
        browser_integration: false,
    };
    store.save(&settings).unwrap();
    assert_eq!(store.load().unwrap(), settings);
}

#[test]
fn missing_fields_use_defaults() {
    let (_dir, store) = store_in_tempdir();
    std::fs::create_dir_all(store.path().parent().unwrap()).unwrap();
    std::fs::write(store.path(), "theme = \"light\"\n").unwrap();

    let loaded = store.load().unwrap();
    assert_eq!(loaded.theme, Theme::Light);
    assert_eq!(loaded.auto_lock_minutes, 5);
}

#[test]
fn out_of_range_values_are_clamped() {
    let (_dir, store) = store_in_tempdir();
    std::fs::create_dir_all(store.path().parent().unwrap()).unwrap();
    std::fs::write(
        store.path(),
        "auto_lock_minutes = 0\nclipboard_clear_seconds = 99999\n",
    )
    .unwrap();

    let loaded = store.load().unwrap();
    assert_eq!(loaded.auto_lock_minutes, 1);
    assert_eq!(loaded.clipboard_clear_seconds, 300);
}

#[test]
fn corrupt_file_is_an_error() {
    let (_dir, store) = store_in_tempdir();
    std::fs::create_dir_all(store.path().parent().unwrap()).unwrap();
    std::fs::write(store.path(), "das ist {{ kein toml").unwrap();
    assert!(store.load().is_err());
}

#[test]
fn explicit_vault_path_wins_over_default() {
    let settings = Settings {
        vault_path: Some(PathBuf::from("/irgendwo/tresor.rpwm")),
        ..Default::default()
    };
    assert_eq!(
        settings.effective_vault_path().unwrap(),
        PathBuf::from("/irgendwo/tresor.rpwm")
    );
}

#[test]
fn browser_integration_is_off_by_default() {
    assert!(!Settings::default().browser_integration);
}