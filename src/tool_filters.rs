use rmcp::handler::server::router::tool::ToolRouter;

use crate::config::{self, ConfigData};
use crate::CodeSceneServer;

pub(crate) const API_ONLY_TOOLS: &[&str] = &[
    "show_mcp_usage_overview",
    "select_project",
    "list_technical_debt_goals_for_project",
    "list_technical_debt_goals_for_project_file",
    "list_technical_debt_hotspots_for_project",
    "list_technical_debt_hotspots_for_project_file",
    "list_code_health_tasks",
    "list_code_health_work_sessions",
    "start_code_health_work_session",
    "heartbeat_code_health_work_session",
    "code_ownership_for_path",
];

pub(crate) const ARCHITECTURE_VERIFICATION_TOOLS: &[&str] = &[
    "get_architecture_verification",
    "generate_architecture_adl",
    "get_architecture_edge_evidence",
    "get_architecture_verification_history",
    "get_architecture_adl_spec",
];

pub(crate) fn architecture_verification_enabled() -> bool {
    std::env::var("CS_FLAG_ARCH_VERIF")
        .is_ok_and(|value| matches!(value.trim().to_ascii_lowercase().as_str(), "1" | "true"))
}

/// Tools that cannot be disabled via `enabled_tools` config.
pub(crate) const ALWAYS_ENABLED_TOOLS: &[&str] = &[
    "get_config",
    "set_config",
    "login",
    "logout",
    "switch_account",
];

pub(crate) fn remove_standalone_tools(router: &mut ToolRouter<CodeSceneServer>) {
    for name in API_ONLY_TOOLS {
        router.remove_route(name);
    }
    remove_architecture_verification_tools(router);
}

pub(crate) fn remove_architecture_verification_tools(router: &mut ToolRouter<CodeSceneServer>) {
    for name in ARCHITECTURE_VERIFICATION_TOOLS {
        router.remove_route(name);
    }
}

/// Tools that cannot work in Docker (OAuth browser callback is unsupported).
pub(crate) fn remove_docker_unsupported_tools(router: &mut ToolRouter<CodeSceneServer>) {
    router.remove_route("login");
    router.remove_route("switch_account");
}

pub(crate) fn apply_enabled_tools_filter(
    router: &mut ToolRouter<CodeSceneServer>,
    config_data: &ConfigData,
) {
    let enabled = match config::enabled_tools(config_data) {
        Some(set) => set,
        None => return,
    };
    let all_names: Vec<String> = router
        .list_all()
        .iter()
        .map(|t| t.name.to_string())
        .collect();
    for name in all_names {
        if !ALWAYS_ENABLED_TOOLS.contains(&name.as_str()) && !enabled.contains(&name) {
            router.remove_route(&name);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn architecture_verification_requires_a_truthy_opt_in() {
        let _guard = config::lock_test_env();
        assert!(!architecture_verification_enabled());
        for value in ["", "false", "0", "yes", "invalid"] {
            std::env::set_var("CS_FLAG_ARCH_VERIF", value);
            assert!(!architecture_verification_enabled(), "{value}");
        }
        for value in ["true", "1", " TRUE "] {
            std::env::set_var("CS_FLAG_ARCH_VERIF", value);
            assert!(architecture_verification_enabled(), "{value}");
        }
    }
}
