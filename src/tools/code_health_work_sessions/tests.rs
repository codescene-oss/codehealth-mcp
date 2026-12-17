use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::CallToolResult;

use crate::http::{tests::MockHttpClient, HttpResponse, Method};
use crate::tests::{self, MockCliRunner};
use crate::tools::{HeartbeatWorkSessionParam, ListWorkSessionsParam, StartWorkSessionParam};
use crate::CodeSceneServer;

const SESSION: &str = r#"{"id":9,"goalId":4,"actorDisplayName":"Ada","state":"active","expiresAt":"2030-01-01T00:02:00Z"}"#;

async fn start(server: &CodeSceneServer, task_id: i64) -> CallToolResult {
    server
        .start_code_health_work_session(Parameters(StartWorkSessionParam { task_id }))
        .await
        .unwrap()
}

async fn heartbeat(server: &CodeSceneServer, task_id: i64, session_id: i64) -> CallToolResult {
    server
        .heartbeat_code_health_work_session(Parameters(HeartbeatWorkSessionParam {
            task_id,
            session_id,
        }))
        .await
        .unwrap()
}

async fn list(server: &CodeSceneServer, task_ids: Vec<i64>) -> CallToolResult {
    server
        .list_code_health_work_sessions(Parameters(ListWorkSessionsParam { task_ids }))
        .await
        .unwrap()
}

fn server(http: MockHttpClient) -> CodeSceneServer {
    tests::make_server_with_mocks(false, MockCliRunner::with_responses(vec![]), http)
}

#[tokio::test]
async fn disabled_tools_do_not_resolve_auth_or_send_requests() {
    let _guard = tests::clear_token();
    let http = MockHttpClient::new(vec![]);
    let requests = http.captured_requests.clone();
    let server = server(http);
    tests::assert_error_contains(&start(&server, 4).await, "disabled");
    tests::assert_error_contains(&heartbeat(&server, 4, 9).await, "disabled");
    tests::assert_error_contains(&list(&server, vec![4]).await, "disabled");
    assert!(requests.lock().unwrap().is_empty());
}

#[tokio::test]
async fn all_tools_require_authentication() {
    let _guard = tests::clear_token();
    std::env::set_var("CS_FLAG_OBJECTIVES", "true");
    let server = tests::make_server(false);
    tests::assert_token_error(&start(&server, 4).await);
    tests::assert_token_error(&heartbeat(&server, 4, 9).await);
    tests::assert_token_error(&list(&server, vec![4]).await);
}

#[tokio::test]
async fn standalone_cannot_use_sessions_even_with_flag() {
    let _guard = tests::set_token("tok");
    std::env::set_var("CS_FLAG_OBJECTIVES", "true");
    let server = tests::make_server(true);
    tests::assert_error_contains(&start(&server, 4).await, "disabled");
    tests::assert_error_contains(&heartbeat(&server, 4, 9).await, "disabled");
    tests::assert_error_contains(&list(&server, vec![4]).await, "disabled");
}

#[tokio::test]
async fn lifecycle_uses_reborn_routes_methods_and_empty_bodies() {
    let _guard = tests::set_token("tok");
    std::env::set_var("CS_FLAG_OBJECTIVES", "true");
    let active = format!(r#"{{"workSessions":[{SESSION}]}}"#);
    let http = MockHttpClient::new(vec![
        HttpResponse {
            status: 201,
            body: SESSION.into(),
        },
        HttpResponse::ok(SESSION),
        HttpResponse::ok(&active),
    ]);
    let requests = http.captured_requests.clone();
    let server = server(http);
    tests::assert_success_contains(&start(&server, 4).await, "Ada");
    tests::assert_success_contains(&heartbeat(&server, 4, 9).await, "expiresAt");
    tests::assert_success_contains(&list(&server, vec![4, 5]).await, "workSessions");
    let requests = requests.lock().unwrap();
    assert_eq!(requests.len(), 3);
    for (request, (method, endpoint)) in requests.iter().zip([
        (Method::Post, "goals/4/work-sessions"),
        (Method::Put, "goals/4/work-sessions/9/heartbeat"),
        (Method::Get, "goal-work-sessions?goalId=4&goalId=5"),
    ]) {
        assert_eq!(request.method, method);
        assert_eq!(request.url, format!("https://codescene.io/api/{endpoint}"));
        assert_eq!(request.headers["Authorization"], "Bearer tok");
        assert_eq!(
            request.body.as_deref(),
            (method != Method::Get).then_some("{}")
        );
    }
}

#[tokio::test]
async fn existing_session_is_returned_without_extra_heartbeat() {
    let _guard = tests::set_token("tok");
    std::env::set_var("CS_FLAG_OBJECTIVES", "true");
    let http = MockHttpClient::new(vec![HttpResponse::ok(SESSION)]);
    let requests = http.captured_requests.clone();
    tests::assert_success_contains(&start(&server(http), 4).await, "expiresAt");
    assert_eq!(requests.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn onprem_uses_credential_root_not_cloud_override() {
    let _guard = tests::set_token("tok");
    std::env::set_var("CS_FLAG_OBJECTIVES", "true");
    std::env::set_var("CS_ONPREM_URL", "https://company.example/codescene/");
    std::env::set_var("CS_CLOUD_REBORN_API_URL", "https://other.example/api");
    let http = MockHttpClient::new(vec![HttpResponse::ok(SESSION)]);
    let requests = http.captured_requests.clone();
    tests::assert_success_contains(&start(&server(http), 4).await, "Ada");
    assert_eq!(
        requests.lock().unwrap()[0].url,
        "https://company.example/codescene/api/goals/4/work-sessions"
    );
}

#[tokio::test]
async fn oauth_credentials_are_supported() {
    let _guard = tests::clear_token();
    std::env::set_var("CS_FLAG_OBJECTIVES", "true");
    let http = MockHttpClient::new(vec![HttpResponse::ok("[]"), HttpResponse::ok(SESSION)]);
    let requests = http.captured_requests.clone();
    let server = tests::make_server_with_mocks(
        false,
        MockCliRunner::with_ok(
            r#"{"status":"signed_in","access-token":"oau_test","api-url":"https://api.codescene.io/api","expires-at":9999999999}"#,
        ),
        http,
    );
    tests::assert_success_contains(&start(&server, 4).await, "Ada");
    assert_eq!(
        requests.lock().unwrap().last().unwrap().headers["Authorization"],
        "Bearer oau_test"
    );
}

#[tokio::test]
async fn rejects_invalid_ids_and_bulk_limits_without_http() {
    let _guard = tests::set_token("tok");
    std::env::set_var("CS_FLAG_OBJECTIVES", "true");
    let http = MockHttpClient::new(vec![]);
    let requests = http.captured_requests.clone();
    let server = server(http);
    tests::assert_error_contains(&start(&server, 0).await, "positive");
    tests::assert_error_contains(&heartbeat(&server, 4, -1).await, "positive");
    tests::assert_error_contains(&list(&server, vec![-1]).await, "positive");
    tests::assert_error_contains(&list(&server, vec![]).await, "1 to 100");
    tests::assert_error_contains(&list(&server, vec![4; 101]).await, "1 to 100");
    assert!(requests.lock().unwrap().is_empty());
}

#[tokio::test]
async fn api_errors_explain_scopes_visibility_and_expired_leases() {
    let _guard = tests::set_token("tok");
    std::env::set_var("CS_FLAG_OBJECTIVES", "true");
    let http = MockHttpClient::new(vec![
        HttpResponse::error(403, r#"{"reason":"scope-missing"}"#),
        HttpResponse::error(409, r#"{"reason":"session-ended"}"#),
        HttpResponse::error(404, "Not found"),
    ]);
    let server = server(http);
    tests::assert_error_contains(&start(&server, 4).await, "ideapi.read/ideapi.write");
    tests::assert_error_contains(&heartbeat(&server, 4, 9).await, "session-ended");
    tests::assert_error_contains(&list(&server, vec![4]).await, "may not support");
}

#[tokio::test]
async fn rejects_malformed_response_and_reports_network_failure() {
    let _guard = tests::set_token("tok");
    std::env::set_var("CS_FLAG_OBJECTIVES", "true");
    let server = server(MockHttpClient::new(vec![
        HttpResponse::ok("<html>"),
        HttpResponse::ok("[]"),
    ]));
    tests::assert_error_contains(&start(&server, 4).await, "JSON parse error");
    tests::assert_error_contains(&heartbeat(&server, 4, 9).await, "Expected a JSON object");
    tests::assert_error_contains(&list(&server, vec![4]).await, "no more responses");
}

#[tokio::test]
async fn insecure_cloud_override_is_rejected_before_sending_credentials() {
    let _guard = tests::set_token("tok");
    std::env::set_var("CS_FLAG_OBJECTIVES", "true");
    std::env::set_var("CS_CLOUD_REBORN_API_URL", "http://remote.example/api");
    let http = MockHttpClient::new(vec![]);
    let requests = http.captured_requests.clone();
    tests::assert_error_contains(&start(&server(http), 4).await, "HTTPS");
    assert!(requests.lock().unwrap().is_empty());
}
