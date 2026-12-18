use std::sync::{Arc, Mutex};

use rmcp::handler::server::wrapper::Parameters;

use super::*;
use crate::http::{tests::MockHttpClient, HttpRequest, HttpResponse};
use crate::tests::{
    assert_error_contains, assert_token_error, clear_token, make_server, make_server_with_mocks,
    set_token, MockCliRunner,
};

const VERIFICATION_PATH: &str =
    "/api/projects/42/analyses/9/experimental/architecture-verification";

fn mock_api(responses: Vec<HttpResponse>) -> (CodeSceneServer, Arc<Mutex<Vec<HttpRequest>>>) {
    let http = MockHttpClient::new(responses);
    let requests = Arc::clone(&http.captured_requests);
    let server = make_server_with_mocks(false, MockCliRunner::with_responses(vec![]), http);
    (server, requests)
}

fn args<T: serde::de::DeserializeOwned>(data: Value) -> Parameters<T> {
    Parameters(serde_json::from_value(data).unwrap())
}

fn project_analysis() -> Parameters<AnalysisParam> {
    Parameters(AnalysisParam {
        project_id: 42,
        analysis_id: Some(9),
    })
}

#[tokio::test]
async fn verification_requires_authentication() {
    let _guard = clear_token();
    let result = make_server(false)
        .get_architecture_verification(args(json!({"project_id":42})))
        .await
        .unwrap();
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
    assert_eq!(
        requests[0].url,
        format!("https://codescene.io{VERIFICATION_PATH}/adl")
    );
    assert_eq!(requests[0].headers["Authorization"], "Bearer test-token");
}

#[tokio::test]
async fn folder_view_resolves_latest_analysis_and_returns_mermaid() {
    let _guard = set_token("test-token");
    std::env::set_var("CS_ONPREM_URL", "https://onprem.example");
    let (server, requests) = mock_api(vec![
        HttpResponse::ok(r#"{"id":9}"#),
        HttpResponse::ok(
            r#"{"mode":"repository","scope":{"id":"physical:root"},"elements":[{"id":"src","label":"src/app"}]}"#,
        ),
    ]);
    let result = server
        .get_architecture_verification(args(json!({"project_id":42,"view":"folder"})))
        .await
        .unwrap();
    let payload = result.structured_content.unwrap();
    assert_eq!(payload["analysis_id"], 9);
    assert_eq!(payload["data"]["scope"]["id"], "physical:root");
    assert_eq!(payload["mermaid"], "flowchart LR\n  n0[\"src/app\"]\n");
    assert_eq!(
        payload["link"],
        "https://onprem.example/42/analyses/9/architecture-verification"
    );
    let requests = requests.lock().unwrap();
    assert_eq!(
        requests[0].url,
        "https://onprem.example/api/v2/projects/42/analyses/latest"
    );
    assert_eq!(
        requests[1].url,
        format!("https://onprem.example{VERIFICATION_PATH}?scope=physical%3Aroot")
    );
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

#[tokio::test]
async fn verification_reports_failure_to_resolve_latest_analysis() {
    let _guard = set_token("test-token");
    let (server, requests) = mock_api(vec![HttpResponse::error(404, "No analyses")]);
    let result = server
        .get_architecture_verification(args(json!({"project_id":42})))
        .await
        .unwrap();
    assert_error_contains(&result, "Error fetching latest analysis");
    assert_eq!(requests.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn generates_adl_with_selected_rules_for_the_requested_scope() {
    let _guard = set_token("test-token");
    let (server, requests) = mock_api(vec![HttpResponse::ok(r#"{"adl":"ADL VERSION 1.1\n"}"#)]);
    let result = server
        .generate_architecture_adl(args(json!({
            "project_id":42,"analysis_id":9,"scope":"physical:d:src/app",
            "include_suggestions":["s-0123456789","s-abcdef0123"]
        })))
        .await
        .unwrap();
    let payload = result.structured_content.unwrap();
    assert_eq!(payload["data"]["adl"], "ADL VERSION 1.1\n");
    assert!(payload.get("mermaid").is_none());
    assert_eq!(requests.lock().unwrap()[0].url, format!("https://codescene.io{VERIFICATION_PATH}/adl?scope=physical%3Ad%3Asrc%2Fapp&include=s-0123456789%2Cs-abcdef0123"));
}

#[tokio::test]
async fn sends_edge_ids_and_returns_evidence() {
    let _guard = set_token("test-token");
    let (server, requests) = mock_api(vec![HttpResponse::ok(r#"{"total":1,"truncated?":false}"#)]);
    let result = server
        .get_architecture_edge_evidence(args(json!({
            "project_id":42,"analysis_id":9,"scope":"e1","source":"e2","target":"e3"
        })))
        .await
        .unwrap();
    assert_eq!(result.structured_content.unwrap()["data"]["total"], 1);
    assert_eq!(
        requests.lock().unwrap()[0].url,
        format!("https://codescene.io{VERIFICATION_PATH}/evidence?scope=e1&source=e2&target=e3")
    );
}

#[tokio::test]
async fn fetches_history_for_the_requested_analysis() {
    let _guard = set_token("test-token");
    let (server, requests) = mock_api(vec![HttpResponse::ok(r#"{"previous-analysis":8}"#)]);
    let result = server
        .get_architecture_verification_history(project_analysis())
        .await
        .unwrap();
    assert_eq!(
        result.structured_content.unwrap()["data"]["previous-analysis"],
        8
    );
    assert_eq!(
        requests.lock().unwrap()[0].url,
        format!("https://codescene.io{VERIFICATION_PATH}/history")
    );
}

#[tokio::test]
async fn reports_api_errors_from_the_adl_specification() {
    let _guard = set_token("test-token");
    let (server, requests) = mock_api(vec![HttpResponse::error(403, "Forbidden")]);
    let result = server
        .get_architecture_adl_spec(project_analysis())
        .await
        .unwrap();
    assert_error_contains(
        &result,
        "Architecture Verification: API error 403: Forbidden",
    );
    assert_eq!(
        requests.lock().unwrap()[0].url,
        format!("https://codescene.io{VERIFICATION_PATH}/adl-spec")
    );
}
