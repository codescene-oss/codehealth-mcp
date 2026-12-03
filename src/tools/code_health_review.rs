use std::path::Path;

use rmcp::model::{CallToolResult, ContentBlock as Content};
use rmcp::ErrorData;

use crate::analytics_attribution::AnalyticsContext;
use crate::cli;
use crate::docker;
use crate::objectives;
use crate::event_properties;
use crate::tools::common::{run_review, tool_error};
use crate::tools::validation::CliCheck;
use crate::tools::FilePathParam;
use crate::{CodeSceneServer, ContextualErrorEvent};

pub(crate) async fn handle(
    server: &CodeSceneServer,
    params: FilePathParam,
) -> Result<CallToolResult, ErrorData> {
    let analytics_context = AnalyticsContext::Path(params.file_path.clone().into());
    if let Some(r) = server
        .require_token_with_context("code-health-review", analytics_context.clone())
        .await
    {
        return Ok(r);
    }
    server.version_checker.check_in_background();
    let file_path = docker::adapt_path_for_docker(Path::new(&params.file_path));
    let fp = Path::new(&file_path);
    if let Err(e) = server.validator.run_checks(&[
        CliCheck::FileExists(fp),
        CliCheck::SupportedFileType(fp),
        CliCheck::InsideGitRepo(fp),
    ]) {
        server.track_contextual_err(
            ContextualErrorEvent {
                error_kind: e.kind,
                tool: "code-health-review",
                detail: e.detail.as_deref(),
                context: analytics_context.clone(),
            },
            &e,
        );
        return Ok(tool_error(&e.message));
    }
    let content_hash = event_properties::hash_file_content(fp);
    let result = run_review(fp, &*server.cli_runner).await;
    match result {
        Ok(output) => {
            let props = event_properties::review_properties(
                Path::new(&params.file_path),
                content_hash.as_deref(),
                &output,
            );
            server.track_with_context("code-health-review", props, analytics_context);
            let output = with_file_tasks(server, fp, output).await;
            let text = server.maybe_version_warning(&output).await;
            Ok(CallToolResult::success(vec![Content::text(text)]))
        }
        Err(e) => {
            server.track_contextual_err(
                ContextualErrorEvent {
                    error_kind: e.kind(),
                    tool: "code-health-review",
                    detail: None,
                    context: analytics_context,
                },
                &e,
            );
            Ok(tool_error(format!("Error: {e}")))
        }
    }
}

/// The repository root of `file` and its path relative to it, with `/` separators.
fn repo_relative(file: &Path) -> Option<(std::path::PathBuf, String)> {
    let file = std::fs::canonicalize(file).ok()?;
    let root = std::fs::canonicalize(cli::find_git_root(&file)?).ok()?;
    let rel = file.strip_prefix(&root).ok()?.to_string_lossy().replace('\\', "/");
    Some((root, rel))
}

/// The `review` JSON with the Tasks covering `file`, see `objectives::with_tasks`.
/// Unchanged in standalone mode, where there are no Tasks, and when it is not JSON.
async fn with_file_tasks(server: &CodeSceneServer, file: &Path, review: String) -> String {
    if server.is_standalone {
        return review;
    }
    let Some((root, rel)) = repo_relative(file) else {
        return review;
    };
    let Some(tasks) = objectives::tasks_for_files(&*server.cli_runner, &root, &[rel]).await else {
        return review;
    };
    match serde_json::from_str::<serde_json::Value>(&review) {
        Ok(serde_json::Value::Object(mut map)) => {
            map.insert("tasks".into(), tasks);
            serde_json::Value::Object(map).to_string()
        }
        _ => review,
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use rmcp::handler::server::wrapper::Parameters;

    use crate::analytics_attribution::AnalyticsContext;
    use crate::tests::{
        assert_error_contains, assert_success_contains, assert_token_error, clear_token,
        make_cli_mock_server, make_failing_validator_server, make_server, set_token, MockCliRunner,
    };
    use crate::tools::FilePathParam;
    use crate::{RecordedTrackingCall, TrackingProbe};

    fn path_context(path: &str) -> AnalyticsContext {
        AnalyticsContext::Path(PathBuf::from(path))
    }

    async fn review_file(
        server: &crate::CodeSceneServer,
        file_path: &str,
    ) -> rmcp::model::CallToolResult {
        let params = FilePathParam {
            file_path: file_path.to_string(),
        };
        server.code_health_review(Parameters(params)).await.unwrap()
    }

    fn error_event(error_kind: &str, path: &str) -> RecordedTrackingCall {
        RecordedTrackingCall::Error {
            tool: "code-health-review".to_string(),
            error_kind: error_kind.to_string(),
            context: path_context(path),
        }
    }

    #[tokio::test]
    async fn rejects_missing_token() {
        let _g = clear_token();
        let params = FilePathParam {
            file_path: "/tmp/f.rs".to_string(),
        };
        let mut server = make_server(false);
        let probe = TrackingProbe::install(&mut server);
        let result = server
            .code_health_review(Parameters(params))
            .await
            .unwrap();
        assert_token_error(&result);
        probe.assert_single(error_event("authentication_unavailable", "/tmp/f.rs"));
    }

    #[tokio::test]
    async fn validation_failure_returns_error() {
        let _g = set_token("tok");
        let mut server = make_failing_validator_server(
            "unsupported_file_type",
            "File type not supported: .xyz",
        );
        let probe = TrackingProbe::install(&mut server);
        let result = review_file(&server, "/tmp/test.xyz").await;
        assert_error_contains(&result, "File type not supported");
        probe.assert_single(error_event("unsupported_file_type", "/tmp/test.xyz"));
    }

    #[tokio::test]
    async fn success_returns_cli_output() {
        let _g = set_token("tok");
        let mut server = make_cli_mock_server(MockCliRunner::with_ok(
            r#"{"score":9.5,"review":[]}"#,
        ));
        let probe = TrackingProbe::install(&mut server);
        let result = review_file(&server, "/tmp/test.rs").await;
        assert_success_contains(&result, "9.5");
        probe.assert_single(RecordedTrackingCall::Event {
                name: "code-health-review".to_string(),
                context: path_context("/tmp/test.rs"),
            });
    }

    #[tokio::test]
    async fn uses_stored_oauth_session_when_env_token_missing() {
        let _g = clear_token();
        let auth_token = r#"{"status":"signed_in","access-token":"oau_test","api-url":"https://api.codescene.io/api","expires-at":9999999999}"#;
        let cli = MockCliRunner::with_responses(vec![
            Ok(auth_token.to_string()),
            Ok(r#"[{"score":9.5,"review":[]}]"#.to_string()),
        ]);
        let calls = cli.calls();
        let server = make_cli_mock_server(cli);
        let result = review_file(&server, "/tmp/test.rs").await;

        assert_success_contains(&result, "9.5");
        let calls = calls.lock().unwrap();
        assert_eq!(calls.len(), 2);
        assert_eq!(
            calls[0],
            [
                "auth",
                "token",
                "--client",
                "mcp",
                "--output-format",
                "json"
            ]
        );
        assert_eq!(calls[1][0], "review");
    }

    #[tokio::test]
    async fn error_returns_tool_error() {
        let _g = set_token("tok");
        let mut server = make_cli_mock_server(MockCliRunner::with_err(1, "review failed"));
        let probe = TrackingProbe::install(&mut server);
        let result = review_file(&server, "/tmp/test.rs").await;
        assert_error_contains(&result, "review failed");
        probe.assert_single(error_event("non_zero_exit", "/tmp/test.rs"));
    }
    fn repo_with_file() -> (tempfile::TempDir, String) {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(dir.path().join(".git")).unwrap();
        std::fs::create_dir_all(dir.path().join("src")).unwrap();
        let file = dir.path().join("src/orders.py");
        std::fs::write(&file, "def f():\n    return 1\n").unwrap();
        (dir, file.to_string_lossy().to_string())
    }

    const TASKS: &str = r#"{"state":"ok","objectives":[{"kind":"goal","id":4,"metric-id":"hotspot-code-health",
        "threshold":{"operator":"greater-than-or-equal","mode":"absolute","value":9.0},
        "local":{"result":"violated","reason":"threshold-not-met",
        "files":[{"path":"src/orders.py","result":"violated","reason":"threshold-not-met","value":6.0,"comparison-value":9.0}]}}]}"#;

    #[tokio::test]
    async fn adds_the_tasks_covering_the_file() {
        let _g = set_token("tok");
        let (_dir, file) = repo_with_file();
        let cli = MockCliRunner::with_responses(vec![
            Ok(r#"{"score":6.0,"review":[]}"#.to_string()),
            Ok(TASKS.to_string()),
        ]);
        let calls = cli.calls();
        let server = make_cli_mock_server(cli);
        let result = review_file(&server, &file).await;
        let text = crate::tests::result_text(&result);
        let review: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(review["score"], serde_json::json!(6.0));
        assert_eq!(review["tasks"]["summary"]["open"], serde_json::json!(1));
        assert_eq!(
            review["tasks"]["groups"][0]["tasks"][0]["files"][0]["needs"],
            serde_json::json!(9.0)
        );
        assert_eq!(
            calls.lock().unwrap()[1].last().map(String::as_str),
            Some("--path=src/orders.py")
        );
    }

    #[tokio::test]
    async fn keeps_the_review_when_tasks_cannot_be_read() {
        let _g = set_token("tok");
        let (_dir, file) = repo_with_file();
        let review = r#"{"score":6.0,"review":[]}"#;
        let cli = MockCliRunner::with_responses(vec![
            Ok(review.to_string()),
            Err(crate::errors::CliError::NonZeroExit { code: 1, stderr: "boom".into() }),
        ]);
        let server = make_cli_mock_server(cli);
        let result = review_file(&server, &file).await;
        assert_eq!(crate::tests::result_text(&result), review);
    }

}
