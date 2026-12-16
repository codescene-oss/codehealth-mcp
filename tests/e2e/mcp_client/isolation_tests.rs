//! Component tests for the harness; these never launch the product.
use super::*;

fn client_environment(client: &MCPClient) -> std::collections::HashMap<String, String> {
    client
        .build_command()
        .get_envs()
        .map(|(key, value)| {
            (
                key.to_str().unwrap().to_string(),
                value.unwrap().to_str().unwrap().to_string(),
            )
        })
        .collect()
}

#[test]
fn clients_have_independent_storage_roots() {
    let first = MCPClient::new(vec!["unused-command".into()], vec![], None);
    let second = MCPClient::new(vec!["unused-command".into()], vec![], None);
    let first_env = client_environment(&first);
    let second_env = client_environment(&second);
    for key in crate::test_environment::STORAGE_VARS {
        assert!(std::path::Path::new(&first_env[*key]).starts_with(first._sandbox.path()));
        assert!(std::path::Path::new(&second_env[*key]).starts_with(second._sandbox.path()));
        assert_ne!(first_env[*key], second_env[*key]);
    }
}

#[test]
fn explicit_fixture_config_and_cli_home_take_precedence_over_default_sandbox() {
    let fixture = tempfile::tempdir().unwrap();
    let client = MCPClient::new(
        vec!["unused-command".into()],
        ["CS_CONFIG_DIR", "CODESCENE_HOME"]
            .into_iter()
            .map(|key| {
                (
                    key.to_string(),
                    fixture.path().to_str().unwrap().to_string(),
                )
            })
            .collect(),
        None,
    );
    let env = client_environment(&client);
    assert_eq!(env["CS_CONFIG_DIR"], fixture.path().to_str().unwrap());
    assert_eq!(env["CODESCENE_HOME"], fixture.path().to_str().unwrap());
}
