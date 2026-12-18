mod mermaid;

use rmcp::model::{CallToolResult, ContentBlock as Content};
use rmcp::schemars;
use rmcp::ErrorData;
use serde::Deserialize;
use serde_json::{json, Value};

use crate::analytics_attribution::AnalyticsContext;
use crate::api_client::query_reborn_api;
use crate::errors::ApiError;
use crate::tools::codescene_links::analysis_base;
use crate::tools::common::{latest_analysis_id, tool_error};
use crate::{CodeSceneServer, ContextualErrorEvent};

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct AnalysisParam {
    /// CodeScene project ID from select_project.
    pub project_id: i64,
    /// Analysis ID. Omit for the latest analysis; reuse the returned ID for follow-up calls.
    pub analysis_id: Option<i64>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct ScopedAnalysisParam {
    #[serde(flatten)]
    analysis: AnalysisParam,
    /// Scope ID from the verification response (an element's scope-id when present, otherwise its id).
    /// Omit for the default scope. Use physical:* IDs for folder scopes of an ADL-governed analysis.
    scope: Option<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
enum ArchitectureView {
    /// Show repository ADL elements if available, or the generated architecture if there is no ADL.
    Adl,
    /// Show the analyzed folder structure, even when the repository has ADL.
    Folder,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct VerificationParam {
    #[serde(flatten)]
    scoped: ScopedAnalysisParam,
    /// Root view when no scope ID is supplied. Defaults to adl.
    view: Option<ArchitectureView>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct AdlParam {
    #[serde(flatten)]
    scoped: ScopedAnalysisParam,
    /// IDs from suggested-rules to include in generated ADL. Omit to use only observed dependencies.
    include_suggestions: Option<Vec<String>>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct EvidenceParam {
    #[serde(flatten)]
    scoped: ScopedAnalysisParam,
    /// Source element ID from the edge's source-id field.
    source: String,
    /// Target element ID from the edge's target-id field.
    target: String,
}

#[derive(Clone, Copy)]
enum Operation {
    Verification,
    Adl,
    Evidence,
    History,
    AdlSpec,
}

struct Analysis {
    project_id: i64,
    analysis_id: i64,
}

impl Analysis {
    fn endpoint(&self, operation: Operation) -> String {
        format!(
            "projects/{}/analyses/{}/experimental/architecture-verification{}",
            self.project_id,
            self.analysis_id,
            operation.suffix()
        )
    }

    fn page_link(&self, web_root: Option<&str>) -> String {
        let base = analysis_base(self.project_id, self.analysis_id, web_root);
        format!("{base}/architecture-verification")
    }
}

impl Operation {
    fn event(self) -> &'static str {
        match self {
            Self::Verification => "get-architecture-verification",
            Self::Adl => "generate-architecture-adl",
            Self::Evidence => "get-architecture-edge-evidence",
            Self::History => "get-architecture-verification-history",
            Self::AdlSpec => "get-architecture-adl-spec",
        }
    }

    fn suffix(self) -> &'static str {
        match self {
            Self::Verification => "",
            Self::Adl => "/adl",
            Self::Evidence => "/evidence",
            Self::History => "/history",
            Self::AdlSpec => "/adl-spec",
        }
    }
}

fn scope_query(scope: Option<String>) -> Vec<(String, String)> {
    scope
        .into_iter()
        .map(|id| ("scope".to_string(), id))
        .collect()
}

pub(crate) async fn verification(
    server: &CodeSceneServer,
    params: VerificationParam,
) -> Result<CallToolResult, ErrorData> {
    let scope = params.scoped.scope.or(match params.view {
        Some(ArchitectureView::Folder) => Some("physical:root".to_string()),
        _ => None,
    });
    handle(
        server,
        params.scoped.analysis,
        Operation::Verification,
        scope_query(scope),
    )
    .await
}

pub(crate) async fn adl(
    server: &CodeSceneServer,
    params: AdlParam,
) -> Result<CallToolResult, ErrorData> {
    let mut query = scope_query(params.scoped.scope);
    if let Some(ids) = params.include_suggestions.filter(|ids| !ids.is_empty()) {
        query.push(("include".to_string(), ids.join(",")));
    }
    handle(server, params.scoped.analysis, Operation::Adl, query).await
}

pub(crate) async fn evidence(
    server: &CodeSceneServer,
    params: EvidenceParam,
) -> Result<CallToolResult, ErrorData> {
    let mut query = scope_query(params.scoped.scope);
    query.extend([
        ("source".to_string(), params.source),
        ("target".to_string(), params.target),
    ]);
    handle(server, params.scoped.analysis, Operation::Evidence, query).await
}

pub(crate) async fn history(
    server: &CodeSceneServer,
    params: AnalysisParam,
) -> Result<CallToolResult, ErrorData> {
    handle(server, params, Operation::History, vec![]).await
}

pub(crate) async fn adl_spec(
    server: &CodeSceneServer,
    params: AnalysisParam,
) -> Result<CallToolResult, ErrorData> {
    handle(server, params, Operation::AdlSpec, vec![]).await
}

async fn handle(
    server: &CodeSceneServer,
    params: AnalysisParam,
    operation: Operation,
    query: Vec<(String, String)>,
) -> Result<CallToolResult, ErrorData> {
    let event = operation.event();
    let project_id = params.project_id;
    let credential = match server.require_project_api(event, project_id).await {
        Ok(credential) => credential,
        Err(result) => return Ok(result),
    };
    server.version_checker.check_in_background();
    let analysis_id = match params.analysis_id {
        Some(id) => id,
        None => match latest_analysis_id(server, &credential, project_id, event).await {
            Ok(id) => id,
            Err(result) => return Ok(result),
        },
    };
    let analysis = Analysis {
        project_id,
        analysis_id,
    };
    let endpoint = analysis.endpoint(operation);
    let link = analysis.page_link(credential.web_root().as_deref());
    let response = query_reborn_api(&endpoint, &query, &*server.http_client, &credential)
        .await
        .and_then(|data| check_folder_view(&query, data))
        .and_then(|data| payload(operation, analysis, link, data));
    Ok(present(server, event, project_id, response).await)
}

fn check_folder_view(query: &[(String, String)], data: Value) -> Result<Value, ApiError> {
    if data["mode"] != "repository" {
        return Ok(data);
    }
    let physical = |id: &str| id.starts_with("physical:");
    let requested = query
        .iter()
        .any(|(key, value)| key == "scope" && physical(value));
    let returned = data["scope"]["id"].as_str().is_some_and(physical);
    if requested && !returned {
        return Err(ApiError::Transport(
            "The CodeScene instance returned an ADL scope for a folder request. Upgrade to a version that supports the Folder structure view.".into(),
        ));
    }
    Ok(data)
}

fn payload(
    operation: Operation,
    analysis: Analysis,
    link: String,
    data: Value,
) -> Result<Value, ApiError> {
    let mut result = json!({
        "project_id": analysis.project_id,
        "analysis_id": analysis.analysis_id,
        "link": link,
        "data": data,
    });
    if let Operation::Verification = operation {
        result["mermaid"] = json!(mermaid::render(&result["data"])?);
    }
    Ok(result)
}

async fn present(
    server: &CodeSceneServer,
    event: &str,
    project_id: i64,
    response: Result<Value, ApiError>,
) -> CallToolResult {
    match response {
        Ok(payload) => {
            let context = AnalyticsContext::ExplicitProjectIds(vec![project_id]);
            server.track_with_context(event, json!({"project_id": project_id}), context);
            let text = server.maybe_version_warning(&payload.to_string()).await;
            let mut result = CallToolResult::success(vec![Content::text(text)]);
            result.structured_content = Some(payload);
            result
        }
        Err(error) => {
            server.track_contextual_err(
                ContextualErrorEvent::for_project(error.kind(), event, project_id),
                &error,
            );
            tool_error(error_message(&error))
        }
    }
}

fn error_message(error: &ApiError) -> String {
    let message = format!("Architecture Verification: {error}");
    match error {
        ApiError::Status { status: 403, body }
            if body.contains("missing scopes") && body.contains("restapi.read") =>
        {
            format!("{message}\nUse a CodeScene Personal Access Token with REST API read access (CS_ACCESS_TOKEN). The standard MCP OAuth session does not grant restapi.read.")
        }
        _ => message,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::{tests::MockHttpClient, HttpResponse};
    use crate::tests::{assert_token_error, clear_token, make_server};

    #[tokio::test]
    async fn verification_requires_authentication() {
        let _guard = clear_token();
        let params = serde_json::from_value(json!({"project_id":42})).unwrap();
        let result = verification(&make_server(false), params).await.unwrap();
        assert_token_error(&result);
    }

    #[tokio::test]
    async fn routes_cloud_verification_to_the_web_host() {
        let client = MockHttpClient::new(vec![HttpResponse::ok("{}")]);
        let credential = crate::auth::AuthCredential::OAuth {
            access_token: "test-token".into(),
            onprem_url: None,
        };
        let endpoint = Analysis {
            project_id: 42,
            analysis_id: 9,
        }
        .endpoint(Operation::Adl);
        query_reborn_api(&endpoint, &[], &client, &credential)
            .await
            .unwrap();
        let requests = client.captured_requests.lock().unwrap();
        assert_eq!(requests[0].url, "https://codescene.io/api/projects/42/analyses/9/experimental/architecture-verification/adl");
        assert_eq!(requests[0].headers["Authorization"], "Bearer test-token");
    }

    #[test]
    fn distinguishes_older_folder_responses_from_generated_graphs() {
        let query = scope_query(Some("physical:root".into()));
        let generated = json!({"mode":"generated","scope":{"id":"root"}});
        let repository = json!({"mode":"repository","scope":{"id":"e1"}});
        assert_eq!(
            check_folder_view(&query, generated.clone()).unwrap(),
            generated
        );
        assert!(check_folder_view(&query, repository).is_err());
    }
}
