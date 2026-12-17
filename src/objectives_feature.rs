//! Opt-in boundary for the experimental Policies, Targets, Tasks and work sessions.
use rmcp::handler::server::router::tool::ToolRouter;

use crate::CodeSceneServer;

pub(crate) const TOOLS: &[&str] = &[
    "list_code_health_tasks",
    "list_code_health_work_sessions",
    "start_code_health_work_session",
    "heartbeat_code_health_work_session",
];

pub(crate) fn enabled() -> bool {
    std::env::var("CS_FLAG_OBJECTIVES")
        .is_ok_and(|value| matches!(value.trim().to_ascii_lowercase().as_str(), "1" | "true"))
}

pub(crate) fn configure(router: &mut ToolRouter<CodeSceneServer>, enabled: bool) {
    for route in router.map.values_mut() {
        route.attr.description = route
            .attr
            .description
            .as_deref()
            .map(without_task_section)
            .map(Into::into);
    }
    if !enabled {
        for name in TOOLS {
            router.remove_route(name);
        }
        return;
    }
    describe_task_context(router);
}

fn without_task_section(description: &str) -> String {
    let Some((before, tasks)) = description.split_once("\n\nTasks:") else {
        return description.to_string();
    };
    let Some((_, after)) = tasks.split_once("\n\nOn failure:") else {
        return description.to_string();
    };
    format!("{before}\n\nOn failure:{after}")
}

fn describe_task_context(router: &mut ToolRouter<CodeSceneServer>) {
    for name in [
        "code_health_review",
        "code_health_score",
        "pre_commit_code_health_safeguard",
        "analyze_change_set",
    ] {
        let Some(route) = router.map.get_mut(name) else {
            continue;
        };
        let mut description = route
            .attr
            .description
            .as_deref()
            .unwrap_or_default()
            .to_string();
        if name == "code_health_score" {
            description = description.replace(
                "A string in the format \"Code Health score: <score>\".",
                "A JSON object with `score`, or null with a `message` when no score can be determined.",
            );
        }
        description.push_str(
            "\n\nTasks:\n    Includes `tasks`, as returned by list_code_health_tasks, when open Tasks\n    cover the reviewed files. Prefer fixing an open Task and confirm it with task_id.",
        );
        route.attr.description = Some(description.into());
    }
}

pub(crate) fn unavailable() -> rmcp::model::CallToolResult {
    crate::tools::common::tool_error(
        "Objectives are disabled. Set CS_FLAG_OBJECTIVES=true in the server environment to enable them.",
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flag_requires_explicit_opt_in() {
        let _guard = crate::config::lock_test_env();
        assert!(!enabled());
        for value in ["", "0", "false", "yes", "invalid"] {
            std::env::set_var("CS_FLAG_OBJECTIVES", value);
            assert!(!enabled(), "{value}");
        }
        for value in ["1", "true", " TRUE "] {
            std::env::set_var("CS_FLAG_OBJECTIVES", value);
            assert!(enabled(), "{value}");
        }
    }
}
