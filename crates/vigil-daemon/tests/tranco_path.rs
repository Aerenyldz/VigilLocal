//! Güvenilir site listesi (Tranco) asla çalışma klasörüne göre aranmaz (liste zehirleme önlemi).
use std::path::PathBuf;
use vigil_daemon::resolve_tranco_path;

#[test]
fn absolute_env_path_wins() {
    let abs = std::env::temp_dir().join("t.txt");
    let data = std::env::temp_dir().join("data");
    assert_eq!(resolve_tranco_path(Some(abs.to_string_lossy().into()), Some(&data)), Some(abs));
}

#[test]
fn relative_env_path_is_ignored_in_favor_of_data_dir() {
    let data = std::env::temp_dir().join("data");
    assert_eq!(
        resolve_tranco_path(Some("brand-vault/tranco/tranco_top100k.txt".into()), Some(&data)),
        Some(data.join("tranco_top100k.txt"))
    );
}

#[test]
fn no_working_directory_fallback() {
    assert_eq!(resolve_tranco_path(None, None), None);
    assert_eq!(resolve_tranco_path(Some("göreli/yol.txt".into()), None), None);
}

#[test]
fn data_dir_default() {
    let data = PathBuf::from(std::env::temp_dir()).join("vigil");
    assert_eq!(resolve_tranco_path(None, Some(&data)), Some(data.join("tranco_top100k.txt")));
}
