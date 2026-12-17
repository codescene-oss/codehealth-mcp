use std::path::Path;

use rmcp::model::{CallToolResult, ContentBlock as Content};
use rmcp::ErrorData;

use crate::analytics_attribution::AnalyticsContext;
use crate::docker;
use crate::errors::CliError;
use crate::event_properties;
use crate::objectives;
use crate::tools::common::tool_error;
use crate::tools::validation::CliCheck;
use crate::tools::CodeHealthTasksParam;
use crate::{CodeSceneServer, ContextualErrorEvent};

const TOOL: &str = "list-code-health-tasks";

fn cli_error_message(e: &CliError) -> String {
    match e {
        CliError::NonZeroExit { stderr, .. } if stderr.contains("Invalid arguments") => {
            format!(
                "Error: {e}\n\nThe bundled CodeScene CLI may not support `cs objectives` yet. \
                 Run verify_installation and update the MCP server."
            )
        }
        _ => format!("Error: {e}"),
    }
}

pub(crate) async fn handle(
    server: &CodeSceneServer,
    params: CodeHealthTasksParam,
) -> Result<CallToolResult, ErrorData> {
    if !server.objectives_enabled && !server.is_standalone {
        return Ok(crate::objectives_feature::unavailable());
    }
    let analytics_context = AnalyticsContext::Path(params.git_repository_path.clone().into());
    if let Some(r) = server
        .require_token_with_context(TOOL, analytics_context.clone())
        .await
    {
        return Ok(r);
    }
    if server.is_standalone {
        return Ok(tool_error(
            "This tool requires a CodeScene API token (not a standalone license).",
        ));
    }
    server.version_checker.check_in_background();
    let repo_path = docker::adapt_path_for_docker(Path::new(&params.git_repository_path));
    let rp = Path::new(&repo_path);
    if let Err(e) = server.validator.run_checks(&[CliCheck::InsideGitRepo(rp)]) {
        server.track_contextual_err(
            ContextualErrorEvent {
                error_kind: e.kind,
                tool: TOOL,
                detail: e.detail.as_deref(),
                context: analytics_context.clone(),
            },
            &e,
        );
        return Ok(tool_error(&e.message));
    }
    let project_id = objectives::project_id(params.project_id);
    let args = objectives::objectives_args(project_id.as_deref(), &[]);
    let result = objectives::read_snapshot(&*server.cli_runner, rp, &args).await;
    match result {
        Ok(snapshot) => {
            let presented = objectives::present(&snapshot, params.task_id);
            server.track_with_context(
                TOOL,
                event_properties::tasks_properties(),
                analytics_context,
            );
            let text = serde_json::to_string(&presented).unwrap_or_default();
            let text = server.maybe_version_warning(&text).await;
            Ok(CallToolResult::success(vec![Content::text(text)]))
        }
        Err(e) => {
            server.track_contextual_err(
                ContextualErrorEvent {
                    error_kind: e.kind(),
                    tool: TOOL,
                    detail: None,
                    context: analytics_context,
                },
                &e,
            );
            Ok(tool_error(cli_error_message(&e)))
        }
    }
}

#[cfg(test)]
mod tests {
    use rmcp::handler::server::wrapper::Parameters;

    use crate::tests::{
        assert_error_contains, assert_success_contains, assert_token_error, clear_token,
        make_cli_mock_server, make_failing_validator_server, make_server, set_token, MockCliRunner,
    };
    use crate::tools::CodeHealthTasksParam;

    fn params(project_id: Option<i64>, task_id: Option<i64>) -> CodeHealthTasksParam {
        CodeHealthTasksParam {
            git_repository_path: "/tmp/repo".to_string(),
            project_id,
            task_id,
        }
    }

    async fn assert_tasks_error(server: crate::CodeSceneServer, message: &str) {
        let result = server
            .list_code_health_tasks(Parameters(params(None, None)))
            .await
            .unwrap();
        assert_error_contains(&result, message);
    }

    const SNAPSHOT: &str = r#"{"repo-root":"/tmp/repo","state":"ok","project":{"id":"11","name":"acme"},
        "objectives":[{"kind":"goal","id":2,"metric-id":"average-code-health",
        "threshold":{"operator":"greater-than-or-equal","mode":"absolute","value":8.0},
        "local":{"result":"violated","reason":"threshold-not-met",
        "files":[{"path":"src/orders.js","result":"violated","reason":"threshold-not-met","value":6.0,"comparison-value":8.0}]}}]}"#;

    #[tokio::test]
    async fn rejects_missing_token() {
        let _g = clear_token();
        std::env::set_var("CS_FLAG_OBJECTIVES", "true");
        let result = make_server(false)
            .list_code_health_tasks(Parameters(params(None, None)))
            .await
            .unwrap();
        assert_token_error(&result);
    }

    #[tokio::test]
    async fn rejects_standalone_mode() {
        let _g = set_token("tok");
        let result = make_server(true)
            .list_code_health_tasks(Parameters(params(None, None)))
            .await
            .unwrap();
        assert_error_contains(&result, "requires a CodeScene API token");
    }

    #[tokio::test]
    async fn validation_failure_returns_error() {
        let _g = set_token("tok");
        std::env::set_var("CS_FLAG_OBJECTIVES", "true");
        let server = make_failing_validator_server("not_a_git_repo", "Not inside a git repository");
        assert_tasks_error(server, "Not inside a git repository").await;
    }

    #[tokio::test]
    async fn presents_the_tasks_of_the_snapshot() {
        let _g = set_token("tok");
        std::env::set_var("CS_FLAG_OBJECTIVES", "true");
        let cli = MockCliRunner::with_ok(SNAPSHOT);
        let calls = cli.calls();
        let server = make_cli_mock_server(cli);
        let result = server
            .list_code_health_tasks(Parameters(params(Some(11), None)))
            .await
            .unwrap();
        assert_success_contains(
            &result,
            "\"in_your_checkout\":\"Violated in your checkout\"",
        );
        assert_success_contains(&result, "\"needs\":8.0");
        assert_eq!(
            *calls.lock().unwrap(),
            vec![vec![
                "objectives",
                "--output-format",
                "json",
                "--project-id",
                "11"
            ]]
        );
    }

    #[tokio::test]
    async fn a_cli_without_the_command_says_so() {
        let _g = set_token("tok");
        std::env::set_var("CS_FLAG_OBJECTIVES", "true");
        let server = make_cli_mock_server(MockCliRunner::with_err(
            1,
            "Invalid arguments: [\"objectives\"]",
        ));
        assert_tasks_error(server, "may not support `cs objectives`").await;
    }

    #[tokio::test]
    async fn output_that_is_not_json_is_an_error() {
        let _g = set_token("tok");
        std::env::set_var("CS_FLAG_OBJECTIVES", "true");
        let server = make_cli_mock_server(MockCliRunner::with_ok("not json"));
        assert_tasks_error(server, "Unexpected CS CLI output").await;
    }
}
