//! Component regressions for environment restoration and filesystem/process isolation.
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

use crate::config::{self, EnvOverride};
use crate::test_environment::Sandbox;

const SENTINEL: &str = r#"{"instance_id":"external-sentinel","account_id":"77"}"#;
const CHILD_TEST: &str = "config::test_env::tests::sandbox_child_checks_panic_restoration";

#[test]
fn scoped_override_restores_present_and_absent_values_after_panic() {
    let _guard = config::lock_test_env();
    let inherited = std::env::var_os("CS_CONFIG_DIR").unwrap();
    let result = std::panic::catch_unwind(|| {
        let _config = EnvOverride::set("CS_CONFIG_DIR", "temporary-override");
        let _account = EnvOverride::set("CS_ACCOUNT_ID", "11");
        panic!("exercise scoped override cleanup");
    });
    assert_eq!(
        result.unwrap_err().downcast_ref::<&str>(),
        Some(&"exercise scoped override cleanup")
    );
    assert_eq!(std::env::var_os("CS_CONFIG_DIR"), Some(inherited.clone()));
    assert_eq!(std::env::var_os("CS_ACCOUNT_ID"), None);
}

#[test]
fn unset_override_uses_a_fresh_fallback_for_each_guard() {
    let first = {
        let _guard = config::lock_test_env();
        std::env::remove_var("CS_CONFIG_DIR");
        let mut data = config::ConfigData::default();
        data.values.insert("account_id".into(), "11".into());
        config::save(&data).unwrap();
        config::config_file_path()
    };
    let _guard = config::lock_test_env();
    std::env::remove_var("CS_CONFIG_DIR");
    assert_ne!(config::config_file_path(), first);
    assert_eq!(
        config::load().unwrap().values,
        std::collections::HashMap::new()
    );
    assert!(!first.exists(), "previous guard's sandbox must be removed");
}

fn seed_external_configs(sandbox: &Sandbox) -> Vec<PathBuf> {
    let env = sandbox.environment();
    [
        PathBuf::from(&env["CS_CONFIG_DIR"]),
        PathBuf::from(&env["XDG_CONFIG_HOME"]).join("codehealth-mcp"),
        PathBuf::from(&env["HOME"]).join(".config/codehealth-mcp"),
        PathBuf::from(&env["APPDATA"]).join("codehealth-mcp"),
    ]
    .into_iter()
    .map(|directory| {
        std::fs::create_dir_all(&directory).unwrap();
        let file = directory.join("config.json");
        std::fs::write(&file, SENTINEL).unwrap();
        file
    })
    .collect()
}

fn spawn_isolation_child(sandbox: &Sandbox, report: &Path) -> Child {
    Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            CHILD_TEST,
            "config::test_env::tests::sandbox_child_ignores_unguarded_config_override",
            "config::test_env::tests::sandbox_child_replaces_explicit_cli_home",
            "config::tests::config_dir_uses_env_override",
            "tools::switch_account::tests::switches_by_unique_name_and_slug",
            "--include-ignored",
            "--test-threads=1",
        ])
        .env_clear()
        .envs(sandbox.environment())
        .env("PATH", std::env::var_os("PATH").unwrap_or_default())
        .env("CS_OAUTH_TOKEN", "external-fake-token")
        .env("MCP_TEST_SANDBOX_REPORT", report)
        // Instrumented child test binaries must write their own %p profile;
        // otherwise the exercised subprocess fixtures appear uncovered in CI.
        .envs(std::env::var_os("LLVM_PROFILE_FILE").map(|path| ("LLVM_PROFILE_FILE", path)))
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap()
}

#[test]
fn account_eleven_and_unset_ordering_leave_external_sentinels_unchanged_in_parallel_processes() {
    let _guard = config::lock_test_env();
    let external = Sandbox::new();
    let sentinels = seed_external_configs(&external);
    let cli_home = PathBuf::from(&external.environment()["CODESCENE_HOME"]);
    std::fs::write(cli_home.join("profile-sentinel"), "external-account-77\n").unwrap();
    let reports = [
        external.path().join("child-a"),
        external.path().join("child-b"),
    ];
    let children = reports
        .iter()
        .map(|report| spawn_isolation_child(&external, report))
        .collect::<Vec<_>>();
    for child in children {
        let output = child.wait_with_output().unwrap();
        assert!(
            output.status.success(),
            "{}\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
    }
    for sentinel in sentinels {
        assert_eq!(std::fs::read_to_string(sentinel).unwrap(), SENTINEL);
    }
    assert_eq!(
        std::fs::read_to_string(cli_home.join("profile-sentinel")).unwrap(),
        "external-account-77\n"
    );
    assert!(!cli_home.join("profile-write").exists());
    assert_ne!(
        std::fs::read(&reports[0]).unwrap(),
        std::fs::read(&reports[1]).unwrap()
    );
}

#[test]
#[ignore = "subprocess fixture: invoked with fake external config and credentials only"]
fn sandbox_child_checks_panic_restoration() {
    let inherited = std::env::var_os("CS_CONFIG_DIR").expect("fixture config override");
    let inherited_cli_home = std::env::var_os("CODESCENE_HOME").expect("fixture CLI home override");
    let result = std::panic::catch_unwind(|| {
        let _guard = config::lock_test_env();
        assert_ne!(
            std::env::var_os("CODESCENE_HOME"),
            Some(inherited_cli_home.clone())
        );
        assert_eq!(std::env::var_os("CS_OAUTH_TOKEN"), None);
        let primary = config::config_file_path();
        std::env::remove_var("CS_CONFIG_DIR");
        let fallback = config::config_file_path();
        std::fs::write(
            std::env::var_os("MCP_TEST_SANDBOX_REPORT").unwrap(),
            format!("{}\n{}", primary.display(), fallback.display()),
        )
        .unwrap();
        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        runtime
            .block_on(config::write_env("account_id", "11"))
            .unwrap();
        assert_eq!(config::load().unwrap().values["account_id"], "11");
        panic!("exercise environment guard cleanup");
    });
    assert_eq!(
        result.unwrap_err().downcast_ref::<&str>(),
        Some(&"exercise environment guard cleanup")
    );
    assert_eq!(std::env::var_os("CS_CONFIG_DIR"), Some(inherited.clone()));
    assert_eq!(std::env::var_os("CODESCENE_HOME"), Some(inherited_cli_home));
    assert_eq!(
        std::env::var("CS_OAUTH_TOKEN").unwrap(),
        "external-fake-token"
    );
    {
        let _unset = EnvOverride::unset("CS_CONFIG_DIR");
        assert_eq!(
            config::load().unwrap().values,
            std::collections::HashMap::new()
        );
        assert_ne!(config::config_dir().as_os_str(), inherited.as_os_str());
    }
    let _guard = config::lock_test_env();
    assert_eq!(std::env::var_os("CS_OAUTH_TOKEN"), None);
    assert_eq!(
        config::load().unwrap().values,
        std::collections::HashMap::new()
    );
}

#[cfg(unix)]
#[test]
#[ignore = "subprocess fixture: invoked with a fake inherited CLI home only"]
fn sandbox_child_replaces_explicit_cli_home() {
    use crate::cli::{CliRunner, ProductionCliRunner};
    use crate::test_environment::recording_cli::RecordingCli;

    let inherited = std::env::var_os("CODESCENE_HOME").expect("fixture CLI home override");
    {
        let _guard = config::lock_test_env();
        let home = std::env::var("CODESCENE_HOME").unwrap();
        assert_ne!(std::ffi::OsStr::new(&home), inherited.as_os_str());
        let cli = RecordingCli::new();
        std::env::set_var("CS_CLI_PATH", cli.path());
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        runtime
            .block_on(ProductionCliRunner.run(&["profile-probe"], None))
            .unwrap();
        let report = cli.report();
        assert_eq!(report[0], "profile-probe");
        assert_eq!(report[1], home);
        assert_eq!(report[2], "missing");
        assert_eq!(
            std::fs::read_to_string(RecordingCli::profile_write_path(Path::new(&home))).unwrap(),
            "sandbox-only\n"
        );
    }
    assert_eq!(std::env::var_os("CODESCENE_HOME"), Some(inherited));
}

#[test]
#[ignore = "subprocess fixture: invoked with a fake inherited config only"]
fn sandbox_child_ignores_unguarded_config_override() {
    std::env::var_os("MCP_TEST_SANDBOX_REPORT").expect("requires the isolated subprocess fixture");
    let inherited = std::env::var_os("CS_CONFIG_DIR").expect("fixture config override");
    {
        let _guard = config::lock_test_env();
        assert_ne!(config::config_dir().as_os_str(), inherited.as_os_str());
    }
    assert_eq!(std::env::var_os("CS_CONFIG_DIR"), Some(inherited.clone()));
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    runtime
        .block_on(config::write_env("account_id", "11"))
        .unwrap();
    assert_eq!(config::load().unwrap().values["account_id"], "11");
    assert_ne!(config::config_dir().as_os_str(), inherited.as_os_str());
}
