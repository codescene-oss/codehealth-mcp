//! Component tests for inherited environment filtering and npm cache priming.
use super::*;

#[test]
fn inherited_environment_excludes_user_storage_and_oauth_state() {
    let keys = [
        "HOME",
        "USERPROFILE",
        "CS_CONFIG_DIR",
        "CODESCENE_HOME",
        "XDG_CONFIG_HOME",
        "XDG_CACHE_HOME",
        "XDG_DATA_HOME",
        "APPDATA",
        "LOCALAPPDATA",
        "TMPDIR",
        "TMP",
        "TEMP",
        "CS_ACCOUNT_ID",
        "CS_OAUTH_TOKEN",
        "CS_OAUTH_CLIENT",
        "CS_ACCESS_TOKEN",
        "CS_ONPREM_URL",
        "PATH",
    ];
    assert_eq!(
        keys.into_iter()
            .filter(|key| inherits_test_variable(key))
            .collect::<Vec<_>>(),
        vec!["CS_ACCESS_TOKEN", "CS_ONPREM_URL", "PATH"]
    );
}

#[cfg(unix)]
#[test]
fn cache_priming_requests_only_version_in_isolated_storage() {
    use crate::test_environment::recording_cli::RecordingCli;

    let cli = RecordingCli::new();
    NpmBackend::prime_binary_cache(&cli.path(), 42);
    let lines = cli.report();
    assert_eq!(lines[0], "--version");
    let cli_home = Path::new(&lines[1]);
    assert_eq!(lines[2], "missing");
    let home = Path::new(&lines[3]);
    let config = Path::new(&lines[4]);
    assert_eq!(cli_home.file_name().unwrap(), "codescene_home");
    assert_eq!(home.file_name().unwrap(), "home");
    assert_eq!(config.file_name().unwrap(), "cs_config_dir");
    assert_eq!(cli_home.parent(), home.parent());
    assert_eq!(home.parent(), config.parent());
    assert!(!home.exists(), "cache-priming sandbox must be cleaned up");
    assert!(!RecordingCli::profile_write_path(cli_home).exists());
}
