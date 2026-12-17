use std::path::Path;

use rmcp::model::{CallToolResult, ContentBlock as Content};
use rmcp::ErrorData;

use crate::analytics_attribution::AnalyticsContext;
use crate::docker;
use crate::event_properties;
use crate::objectives;
use crate::tools::common::{extract_score, run_review, tool_error};
use crate::tools::validation::CliCheck;
use crate::tools::FilePathParam;
use crate::{CodeSceneServer, ContextualErrorEvent};

pub(crate) async fn handle(
    server: &CodeSceneServer,
    params: FilePathParam,
) -> Result<CallToolResult, ErrorData> {
    let analytics_context = AnalyticsContext::Path(params.file_path.clone().into());
    if let Some(r) = server
        .require_token_with_context("code-health-score", analytics_context.clone())
        .await
    {
        return Ok(r);
    }
    server.version_checker.check_in_background();
    let file_path = docker::adapt_path_for_docker(Path::new(&params.file_path));
    let fp = Path::new(&file_path);
    if let Err(e) = server.validator.run_checks(&[
        CliCheck::FileExists(fp),
        // No InsideGitRepo check: the CLI reviews a single file outside
        // git (it only warns on stderr), using the default Code Health rules.
        CliCheck::SupportedFileType(fp),
    ]) {
        server.track_validation_failure("code-health-score", &e, analytics_context.clone());
        return Ok(tool_error(&e.message));
    }
    let content_hash = event_properties::hash_file_content(fp);
    let result = run_review(fp, &*server.cli_runner).await;
    match result {
        Ok(output) => {
            let score = extract_score(&output);
            let props = event_properties::score_properties(
                Path::new(&params.file_path),
                content_hash.as_deref(),
                score,
            );
            server.track_with_context("code-health-score", props, analytics_context);
            let msg = if server.objectives_enabled {
                score_json(score, objectives::tasks_for_file(server, fp).await)
            } else {
                score.map_or_else(
                    || "Could not determine Code Health score.".to_string(),
                    |score| format!("Code Health score: {score}"),
                )
            };
            let text = server.maybe_version_warning(&msg).await;
            Ok(CallToolResult::success(vec![Content::text(text)]))
        }
        Err(e) => {
            server.track_contextual_err(
                ContextualErrorEvent {
                    error_kind: e.kind(),
                    tool: "code-health-score",
                    detail: None,
                    context: analytics_context,
                },
                &e,
            );
            Ok(tool_error(format!("Error: {e}")))
        }
    }
}

/// The JSON answer: the `score`, or null with a message when there is none, and the
/// `tasks` left to fix about the file when there are any.
fn score_json(score: Option<f64>, tasks: Option<serde_json::Value>) -> String {
    let mut result = serde_json::json!({ "score": score });
    if score.is_none() {
        result["message"] = "Could not determine Code Health score.".into();
    }
    if let Some(tasks) = tasks {
        result["tasks"] = tasks;
    }
    result.to_string()
}

#[cfg(test)]
mod tests {
    use rmcp::handler::server::wrapper::Parameters;
    use rmcp::model::CallToolResult;

    use crate::tests::{
        assert_error_contains, assert_success_contains, assert_token_error, clear_token,
        make_check_recording_server, make_cli_mock_server, make_failing_validator_server,
        make_server, set_token, MockCliRunner,
    };
    use crate::tools::FilePathParam;

    #[tokio::test]
    async fn rejects_missing_token() {
        let _g = clear_token();
        let params = FilePathParam {
            file_path: "/tmp/f.rs".to_string(),
        };
        let result = make_server(false)
            .code_health_score(Parameters(params))
            .await
            .unwrap();
        assert_token_error(&result);
    }

    async fn score_file(server: &crate::CodeSceneServer, file_path: &str) -> CallToolResult {
        let params = FilePathParam {
            file_path: file_path.to_string(),
        };
        server.code_health_score(Parameters(params)).await.unwrap()
    }

    fn json_of(result: &CallToolResult) -> serde_json::Value {
        serde_json::from_str(crate::tests::result_text(result)).unwrap()
    }

    #[tokio::test]
    async fn validation_failure_returns_error() {
        let _g = set_token("tok");
        let server =
            make_failing_validator_server("file_not_found", "File not found: /tmp/missing.rs");
        let result = score_file(&server, "/tmp/missing.rs").await;
        assert_error_contains(&result, "File not found");
    }

    #[tokio::test]
    async fn success_returns_score() {
        let _g = set_token("tok");
        std::env::set_var("CS_FLAG_OBJECTIVES", "true");
        let server = make_cli_mock_server(MockCliRunner::with_ok(r#"[{"score":8.5,"review":[]}]"#));
        let result = score_file(&server, "/tmp/test.rs").await;
        assert_eq!(json_of(&result), serde_json::json!({"score": 8.5}));
    }

    #[tokio::test]
    async fn no_score_in_output() {
        let _g = set_token("tok");
        std::env::set_var("CS_FLAG_OBJECTIVES", "true");
        let server = make_cli_mock_server(MockCliRunner::with_ok(r#"{"review":[]}"#));
        let result = score_file(&server, "/tmp/test.rs").await;
        assert_eq!(
            json_of(&result),
            serde_json::json!({"score": null, "message": "Could not determine Code Health score."})
        );
    }

    #[tokio::test]
    async fn error_returns_tool_error() {
        let _g = set_token("tok");
        let server = make_cli_mock_server(MockCliRunner::with_err(1, "score failed"));
        let result = score_file(&server, "/tmp/test.rs").await;
        assert_error_contains(&result, "score failed");
    }

    fn repo_with_file() -> (tempfile::TempDir, String) {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join(".git")).unwrap();
        std::fs::create_dir_all(dir.path().join("src")).unwrap();
        let file = dir.path().join("src/orders.py");
        std::fs::write(&file, "def f():\n    return 1\n").unwrap();
        (dir, file.to_string_lossy().to_string())
    }

    fn snapshot_with_task(result: &str) -> String {
        serde_json::json!({"state": "ok", "objectives": [{
            "kind": "goal", "id": 4, "metric-id": "hotspot-code-health",
            "threshold": {"operator": "greater-than-or-equal", "mode": "absolute", "value": 9.0},
            "local": {"result": result, "reason": "threshold-not-met",
                      "files": [{"path": "src/orders.py", "result": result,
                                 "reason": "threshold-not-met", "value": 6.0, "comparison-value": 9.0}]}}]})
        .to_string()
    }

    async fn score_with_snapshot(snapshot: String) -> (serde_json::Value, Vec<Vec<String>>) {
        let (_dir, file) = repo_with_file();
        let cli = MockCliRunner::with_responses(vec![
            Ok(r#"{"score":6.0,"review":[]}"#.to_string()),
            Ok(snapshot),
        ]);
        let calls = cli.calls();
        let server = make_cli_mock_server(cli);
        let result = json_of(&score_file(&server, &file).await);
        let calls = calls.lock().unwrap().clone();
        (result, calls)
    }

    #[tokio::test]
    async fn adds_the_tasks_left_to_fix_about_the_file() {
        let _g = set_token("tok");
        std::env::set_var("CS_FLAG_OBJECTIVES", "true");
        let (result, calls) = score_with_snapshot(snapshot_with_task("violated")).await;
        assert_eq!(result["score"], serde_json::json!(6.0));
        assert_eq!(result["tasks"]["summary"]["open"], serde_json::json!(1));
        assert_eq!(
            result["tasks"]["groups"][0]["tasks"][0]["files"][0]["needs"],
            serde_json::json!(9.0)
        );
        assert_eq!(
            calls[1].last().map(String::as_str),
            Some("--path=src/orders.py")
        );
    }

    #[tokio::test]
    async fn leaves_out_tasks_already_fixed() {
        let _g = set_token("tok");
        std::env::set_var("CS_FLAG_OBJECTIVES", "true");
        let (result, _) = score_with_snapshot(snapshot_with_task("satisfied")).await;
        assert_eq!(result, serde_json::json!({"score": 6.0}));
    }

    #[tokio::test]
    async fn disabled_preserves_legacy_score_without_objectives_calls() {
        let _guard = set_token("tok");
        let (_dir, file) = repo_with_file();
        let cli = MockCliRunner::with_responses(vec![
            Ok(r#"{"score":6.0,"review":[]}"#.into()),
            Ok(r#"{"review":[]}"#.into()),
        ]);
        let calls = cli.calls();
        let server = make_cli_mock_server(cli);
        assert_eq!(
            crate::tests::result_text(&score_file(&server, &file).await),
            "Code Health score: 6"
        );
        assert_eq!(
            crate::tests::result_text(&score_file(&server, &file).await),
            "Could not determine Code Health score."
        );
        assert_eq!(calls.lock().unwrap().len(), 2);
    }
    #[tokio::test]
    async fn does_not_require_git_repository() {
        let _g = set_token("tok");
        let (server, requested_checks) =
            make_check_recording_server(MockCliRunner::with_ok(r#"{"score":9.5,"review":[]}"#));
        let params = FilePathParam {
            file_path: "/tmp/outside-git/test.rs".to_string(),
        };
        let result = server.code_health_score(Parameters(params)).await.unwrap();
        assert_success_contains(&result, "Code Health score: 9.5");
        assert_eq!(
            *requested_checks.lock().unwrap(),
            ["file_exists", "supported_file_type"]
        );
    }
}
