use std::collections::HashMap;

use serde_json::Value;

use crate::auth::AuthCredential;
use crate::errors::ApiError;
use crate::http::{HttpClient, HttpRequest, HttpResponse, Method};

#[cfg(test)]
pub async fn query_api_with_client(
    endpoint: &str,
    client: &dyn HttpClient,
) -> Result<Value, ApiError> {
    query_api_with_auth(endpoint, client, None).await
}

pub async fn query_api_with_auth(
    endpoint: &str,
    client: &dyn HttpClient,
    credential: Option<&AuthCredential>,
) -> Result<Value, ApiError> {
    let url = format!(
        "{}/{}",
        api_url_for(credential)?,
        endpoint.trim_start_matches('/')
    );
    query_api_url_with_auth(&url, client, credential).await
}

/// Cloud serves the UI's API on its web host. On-prem serves both APIs under `/api`.
pub(crate) async fn query_reborn_api(
    endpoint: &str,
    params: &[(String, String)],
    client: &dyn HttpClient,
    credential: &AuthCredential,
) -> Result<Value, ApiError> {
    let root = match credential.web_root() {
        Some(_) => credential.api_root()?,
        None => "https://codescene.io/api".to_string(),
    };
    let url = api_url_with_query_params(&root, endpoint, params)?;
    query_api_url_with_auth(&url, client, Some(credential)).await
}

async fn query_api_url_with_auth(
    url: &str,
    client: &dyn HttpClient,
    credential: Option<&AuthCredential>,
) -> Result<Value, ApiError> {
    let token = credential.map(AuthCredential::access_token).unwrap_or("");

    let request = HttpRequest {
        method: Method::Get,
        url: url.to_string(),
        headers: build_api_headers(token),
        body: None,
        timeout_secs: 30,
    };

    let resp = client
        .send(request)
        .await
        .map_err(ApiError::Transport)?;

    parse_api_response(resp)
}

pub(crate) fn build_api_headers(token: &str) -> HashMap<String, String> {
    let mut headers = HashMap::from([
        ("Accept".to_string(), "application/json".to_string()),
        (
            "User-Agent".to_string(),
            format!("codehealth-mcp/{}", env!("CS_MCP_VERSION")),
        ),
        ("X-CS-Source".to_string(), "mcp".to_string()),
    ]);
    if !token.is_empty() {
        headers.insert("Authorization".to_string(), format!("Bearer {token}"));
    }
    headers
}

pub(crate) fn parse_api_response(resp: HttpResponse) -> Result<Value, ApiError> {
    if !resp.is_success() {
        return Err(ApiError::Status {
            status: resp.status,
            body: resp.body,
        });
    }
    serde_json::from_str(&resp.body).map_err(|e| ApiError::Status {
        status: resp.status,
        body: format!("JSON parse error: {e}"),
    })
}

/// Hard upper bound on pages fetched by one paginated query, so a buggy or
/// malicious server cannot keep the client fetching forever.
const MAX_PAGES: i64 = 1000;

#[cfg(test)]
pub async fn query_api_list_with_client(
    endpoint: &str,
    client: &dyn HttpClient,
) -> Result<Vec<Value>, ApiError> {
    query_api_list_with_auth(endpoint, client, None).await
}

pub async fn query_api_list_with_auth(
    endpoint: &str,
    client: &dyn HttpClient,
    credential: Option<&AuthCredential>,
) -> Result<Vec<Value>, ApiError> {
    let mut results = Vec::new();
    let mut page = 1;

    while page <= MAX_PAGES {
        let sep = if endpoint.contains('?') { '&' } else { '?' };
        let paged = format!("{endpoint}{sep}page={page}");
        let data = query_api_with_auth(&paged, client, credential).await?;

        let items = match data.as_array() {
            Some(arr) => arr,
            None => return Ok(collect_with_single(results, data)),
        };
        if items.is_empty() {
            return Ok(results);
        }
        results.extend(items.iter().cloned());
        page += 1;
    }

    warn_page_cap_reached(endpoint);
    Ok(results)
}

#[cfg(test)]
pub async fn query_api_keyed_list_with_client(
    endpoint: &str,
    params: &[(String, String)],
    key: &str,
    client: &dyn HttpClient,
) -> Result<Vec<Value>, ApiError> {
    let request = KeyedListRequest {
        endpoint,
        params,
        key,
    };
    query_api_keyed_list_with_auth(&request, client, None).await
}

/// A paginated API request whose items live under `key` in each response page.
pub struct KeyedListRequest<'a> {
    pub endpoint: &'a str,
    pub params: &'a [(String, String)],
    pub key: &'a str,
}

pub async fn query_api_keyed_list_with_auth(
    request: &KeyedListRequest<'_>,
    client: &dyn HttpClient,
    credential: Option<&AuthCredential>,
) -> Result<Vec<Value>, ApiError> {
    let mut all_items = Vec::new();
    let mut current_page: i64 = 1;

    // Count requests ourselves: the server-reported `page`/`max_pages` are untrusted.
    for _ in 0..MAX_PAGES {
        let mut query_params = request.params.to_vec();
        upsert_query_param(&mut query_params, "page", &current_page.to_string());

        let url = endpoint_with_query_params(request.endpoint, &query_params, credential)?;
        let data = query_api_url_with_auth(&url, client, credential).await?;

        let items = data
            .get(request.key)
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        if items.is_empty() {
            return Ok(all_items);
        }
        all_items.extend(items);

        match next_keyed_page(&data, current_page) {
            Some(next) => current_page = next,
            None => return Ok(all_items),
        }
    }

    warn_page_cap_reached(request.endpoint);
    Ok(all_items)
}

/// The page to request after `data`, or `None` when the server reports no more pages.
fn next_keyed_page(data: &Value, current_page: i64) -> Option<i64> {
    let max_pages = data.get("max_pages").and_then(Value::as_i64).unwrap_or(0);
    let page = data
        .get("page")
        .and_then(Value::as_i64)
        .unwrap_or(current_page);
    (max_pages != 0 && page < max_pages).then(|| page + 1)
}

fn warn_page_cap_reached(endpoint: &str) {
    tracing::warn!(
        "Stopped paginating {endpoint} after the {MAX_PAGES}-page limit; results may be incomplete"
    );
}

#[cfg(test)]
pub async fn get_latest_analysis_id(
    project_id: i64,
    client: &dyn HttpClient,
) -> Result<i64, ApiError> {
    get_latest_analysis_id_with_auth(project_id, client, None).await
}

pub async fn get_latest_analysis_id_with_auth(
    project_id: i64,
    client: &dyn HttpClient,
    credential: Option<&AuthCredential>,
) -> Result<i64, ApiError> {
    let endpoint = format!("v2/projects/{project_id}/analyses/latest");
    let data = query_api_with_auth(&endpoint, client, credential).await?;
    data.get("id")
        .and_then(|v| v.as_i64())
        .ok_or_else(|| ApiError::Transport("Missing 'id' in analysis response".into()))
}

fn endpoint_with_query_params(
    endpoint: &str,
    params: &[(String, String)],
    credential: Option<&AuthCredential>,
) -> Result<String, ApiError> {
    api_url_with_query_params(&api_url_for(credential)?, endpoint, params)
}

fn api_url_with_query_params(
    root: &str,
    endpoint: &str,
    params: &[(String, String)],
) -> Result<String, ApiError> {
    let base = format!("{}/{}", root, endpoint.trim_start_matches('/'));
    let mut url = reqwest::Url::parse(&base)
        .map_err(|e| ApiError::Transport(format!("invalid API URL: {e}")))?;
    if !params.is_empty() {
        url.query_pairs_mut().extend_pairs(params);
    }
    Ok(url.to_string())
}

fn api_url_for(credential: Option<&AuthCredential>) -> Result<String, ApiError> {
    match credential {
        Some(auth) => auth.api_root(),
        None => crate::auth::default_api_root(),
    }
}

fn upsert_query_param(params: &mut Vec<(String, String)>, key: &str, value: &str) {
    if let Some((_, v)) = params.iter_mut().find(|(k, _)| k == key) {
        *v = value.to_string();
    } else {
        params.push((key.to_string(), value.to_string()));
    }
}

fn collect_with_single(mut results: Vec<Value>, item: Value) -> Vec<Value> {
    results.push(item);
    results
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config;
    use crate::http::tests::MockHttpClient;

    /// Lock env vars and set up standard API test environment.
    /// Returns a guard that must be held for the duration of the test.
    fn lock_api_env(token: &str) -> crate::config::TestEnvGuard<'static> {
        let guard = config::lock_test_env();
        std::env::remove_var("CS_ONPREM_URL");
        std::env::set_var("CS_ACCESS_TOKEN", token);
        guard
    }

    fn cleanup_api_env() {
        std::env::remove_var("CS_ACCESS_TOKEN");
    }

    fn configured_auth() -> crate::auth::AuthCredential {
        crate::auth::configured_credential().unwrap()
    }

    fn assert_status_error(err: ApiError, expected_status: u16) {
        match err {
            ApiError::Status { status, .. } => assert_eq!(status, expected_status),
            other => panic!("Expected ApiError::Status({expected_status}), got {other:?}"),
        }
    }

    #[test]
    fn default_api_root_cloud() {
        let _lock = config::lock_test_env();
        std::env::remove_var("CS_ONPREM_URL");
        assert_eq!(
            crate::auth::default_api_root().unwrap(),
            "https://api.codescene.io"
        );
    }

    #[test]
    fn default_api_root_onprem() {
        let _lock = config::lock_test_env();
        std::env::set_var("CS_ONPREM_URL", "https://my-instance.com");
        assert_eq!(
            crate::auth::default_api_root().unwrap(),
            "https://my-instance.com/api"
        );
        std::env::remove_var("CS_ONPREM_URL");
    }

    #[test]
    fn default_api_root_onprem_trailing_slash() {
        let _lock = config::lock_test_env();
        std::env::set_var("CS_ONPREM_URL", "https://my-instance.com/");
        assert_eq!(
            crate::auth::default_api_root().unwrap(),
            "https://my-instance.com/api"
        );
        std::env::remove_var("CS_ONPREM_URL");
    }

    #[test]
    fn default_api_root_onprem_http_blocked() {
        let _lock = config::lock_test_env();
        std::env::set_var("CS_ONPREM_URL", "http://my-instance.com");
        assert!(
            crate::auth::default_api_root().is_err(),
            "HTTP URLs should be blocked"
        );
        std::env::remove_var("CS_ONPREM_URL");
    }

    #[test]
    fn parse_api_response_success() {
        let result = parse_api_response(HttpResponse::ok(r#"{"key":"value"}"#)).unwrap();
        assert_eq!(result["key"], "value");
    }

    #[test]
    fn parse_api_response_error_status() {
        let err = parse_api_response(HttpResponse::error(403, "Forbidden")).unwrap_err();
        assert_status_error(err, 403);
    }

    #[test]
    fn parse_api_response_invalid_json() {
        let err = parse_api_response(HttpResponse::ok("not-json")).unwrap_err();
        match err {
            ApiError::Status { status, body } => {
                assert_eq!(status, 200);
                assert!(body.contains("JSON parse error"));
            }
            other => panic!("Expected Status, got {other:?}"),
        }
    }

    #[tokio::test]
    async fn query_api_success() {
        let _g = lock_api_env("test-token");
        let mock = MockHttpClient::always(HttpResponse::ok(r#"{"projects":[]}"#));
        let result = query_api_with_client("v2/projects", &mock).await.unwrap();
        assert_eq!(result["projects"], serde_json::json!([]));
        cleanup_api_env();
    }

    #[tokio::test]
    async fn query_api_sends_correct_headers_and_strips_leading_slash() {
        let _g = lock_api_env("my-token");
        let mock = MockHttpClient::always(HttpResponse::ok(r#"{}"#));
        let captured = mock.captured_requests.clone();

        // First request: normal endpoint
        let auth = configured_auth();
        let _ = query_api_with_auth("v2/test", &mock, Some(&auth)).await;
        // Second request: leading-slash endpoint
        let _ = query_api_with_auth("/v2/test", &mock, Some(&auth)).await;

        let reqs = captured.lock().unwrap();
        assert_eq!(reqs.len(), 2);
        // Normal endpoint
        assert_eq!(reqs[0].method, Method::Get);
        assert!(reqs[0].url.contains("v2/test"));
        assert_eq!(
            reqs[0].headers.get("Authorization").unwrap(),
            "Bearer my-token"
        );
        assert_eq!(reqs[0].headers.get("Accept").unwrap(), "application/json");
        assert!(reqs[0]
            .headers
            .get("User-Agent")
            .is_some_and(|v| v.starts_with("codehealth-mcp/")));
        // Leading slash should not produce double-slash
        assert!(reqs[1].url.ends_with("/v2/test"));
        assert!(!reqs[1].url.contains("//v2"));
        cleanup_api_env();
    }

    #[tokio::test]
    async fn query_api_trims_access_token_before_authorization_header() {
        let _g = lock_api_env("  my-token  ");
        let mock = MockHttpClient::always(HttpResponse::ok(r#"{}"#));
        let captured = mock.captured_requests.clone();

        let auth = configured_auth();
        let _ = query_api_with_auth("v2/test", &mock, Some(&auth)).await;

        let reqs = captured.lock().unwrap();
        assert_eq!(reqs.len(), 1);
        assert_eq!(
            reqs[0].headers.get("Authorization").unwrap(),
            "Bearer my-token"
        );
        cleanup_api_env();
    }

    #[tokio::test]
    async fn query_api_error_status() {
        let _g = lock_api_env("tok");
        assert_query_api_error(MockHttpClient::new(vec![HttpResponse::error(
            401,
            "Unauthorized",
        )]))
        .await;
        cleanup_api_env();
    }

    #[tokio::test]
    async fn query_api_transport_error() {
        let _g = lock_api_env("tok");
        assert_query_api_error(MockHttpClient::new(vec![])).await;
        cleanup_api_env();
    }

    async fn assert_query_api_error(mock: MockHttpClient) {
        match query_api_with_client("v2/projects", &mock)
            .await
            .unwrap_err()
        {
            ApiError::Status { status, .. } => assert_eq!(status, 401),
            ApiError::Transport(_) => {}
            ApiError::Http(_) => {}
        }
    }

    async fn run_list_query(
        responses: Vec<HttpResponse>,
        endpoint: &str,
    ) -> Result<Vec<Value>, ApiError> {
        let mock = MockHttpClient::new(responses);
        query_api_list_with_client(endpoint, &mock).await
    }

    async fn run_keyed_list_query(
        responses: Vec<HttpResponse>,
        endpoint: &str,
        params: &[(String, String)],
        key: &str,
    ) -> Result<Vec<Value>, ApiError> {
        let mock = MockHttpClient::new(responses);
        query_api_keyed_list_with_client(endpoint, params, key, &mock).await
    }

    #[tokio::test]
    async fn query_api_list_paginates_correctly() {
        let _g = lock_api_env("tok");
        // Single page
        let items = run_list_query(
            vec![
                HttpResponse::ok(r#"[{"id":1},{"id":2}]"#),
                HttpResponse::ok(r#"[]"#),
            ],
            "v2/projects",
        )
        .await
        .unwrap();
        assert_eq!(items.len(), 2);
        assert_eq!(items[0]["id"], 1);

        // Multiple pages
        let items = run_list_query(
            vec![
                HttpResponse::ok(r#"[{"id":1}]"#),
                HttpResponse::ok(r#"[{"id":2}]"#),
                HttpResponse::ok(r#"[]"#),
            ],
            "v2/items",
        )
        .await
        .unwrap();
        assert_eq!(items.len(), 2);
        cleanup_api_env();
    }

    #[tokio::test]
    async fn query_api_list_non_array_response() {
        let _g = lock_api_env("tok");
        let items = run_list_query(
            vec![HttpResponse::ok(r#"{"single":"object"}"#)],
            "v2/single",
        )
        .await
        .unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0]["single"], "object");
        cleanup_api_env();
    }

    #[tokio::test]
    async fn query_api_list_appends_page_param_correctly() {
        let _g = lock_api_env("tok");
        let mock = MockHttpClient::new(vec![HttpResponse::ok(r#"[]"#)]);
        let captured = mock.captured_requests.clone();
        let _ = query_api_list_with_client("v2/items?filter=test", &mock).await;
        let reqs = captured.lock().unwrap();
        // Should use '&' since '?' already exists
        assert!(reqs[0].url.contains("filter=test&page=1"));
        cleanup_api_env();
    }

    #[tokio::test]
    async fn query_api_list_error_on_first_page() {
        let _g = lock_api_env("tok");
        assert!(
            run_list_query(vec![HttpResponse::error(500, "Server Error")], "v2/items")
                .await
                .is_err()
        );
        cleanup_api_env();
    }

    #[tokio::test]
    async fn query_api_keyed_list_reads_items_and_paginates() {
        let _g = lock_api_env("tok");
        let items = run_keyed_list_query(
            vec![
                HttpResponse::ok(r#"{"result":[{"id":1}],"page":1,"max_pages":2}"#),
                HttpResponse::ok(r#"{"result":[{"id":2}],"page":2,"max_pages":2}"#),
            ],
            "v2/projects/1/analyses/latest/technical-debt",
            &[("refactoring_targets".to_string(), "true".to_string())],
            "result",
        )
        .await
        .unwrap();
        assert_eq!(items.len(), 2);
        cleanup_api_env();
    }

    #[tokio::test]
    async fn query_api_keyed_list_stops_at_page_cap_despite_huge_max_pages() {
        let _g = lock_api_env("tok");
        let page = format!(
            r#"{{"result":[{{"id":1}}],"page":1,"max_pages":{}}}"#,
            i64::MAX
        );
        let mock = MockHttpClient::new(vec![HttpResponse::ok(&page); MAX_PAGES as usize + 5]);
        let captured = mock.captured_requests.clone();
        let items = query_api_keyed_list_with_client("v2/items", &[], "result", &mock)
            .await
            .unwrap();
        assert_eq!(items.len(), MAX_PAGES as usize);
        assert_eq!(captured.lock().unwrap().len(), MAX_PAGES as usize);
        cleanup_api_env();
    }

    #[tokio::test]
    async fn query_api_list_stops_at_page_cap_when_pages_never_end() {
        let _g = lock_api_env("tok");
        let mock = MockHttpClient::new(vec![
            HttpResponse::ok(r#"[{"id":1}]"#);
            MAX_PAGES as usize + 5
        ]);
        let captured = mock.captured_requests.clone();
        let items = query_api_list_with_client("v2/items", &mock).await.unwrap();
        assert_eq!(items.len(), MAX_PAGES as usize);
        assert_eq!(captured.lock().unwrap().len(), MAX_PAGES as usize);
        cleanup_api_env();
    }

    #[test]
    fn next_keyed_page_follows_server_paging() {
        let next = |body: &str| next_keyed_page(&serde_json::from_str(body).unwrap(), 1);
        assert_eq!(next(r#"{"page":1,"max_pages":3}"#), Some(2));
        assert_eq!(next(r#"{"page":3,"max_pages":3}"#), None);
        assert_eq!(next(r#"{"page":1}"#), None);
        assert_eq!(next(r#"{"max_pages":2}"#), Some(2));
    }

    #[test]
    fn endpoint_with_query_params_appends_correct_separator() {
        let _g = lock_api_env("tok");
        let params = vec![("a".to_string(), "1".to_string())];
        let one = endpoint_with_query_params("v2/test", &params, None).unwrap();
        assert!(one.starts_with("https://api.codescene.io/v2/test?"));
        assert!(one.contains("a=1"));

        let two = endpoint_with_query_params("v2/test?x=y", &params, None).unwrap();
        assert!(two.starts_with("https://api.codescene.io/v2/test?"));
        assert!(two.contains("x=y"));
        assert!(two.contains("a=1"));
        cleanup_api_env();
    }

    #[test]
    fn collect_with_single_appends_item() {
        let result = collect_with_single(vec![serde_json::json!(1)], serde_json::json!(2));
        assert_eq!(result.len(), 2);
        assert_eq!(result[1], 2);
    }

    #[test]
    fn collect_with_single_empty_vec() {
        let result = collect_with_single(vec![], serde_json::json!("only"));
        assert_eq!(result.len(), 1);
        assert_eq!(result[0], "only");
    }

    #[test]
    fn build_api_headers_without_token_omits_authorization() {
        let headers = build_api_headers("");
        assert!(!headers.contains_key("Authorization"));
        assert_eq!(headers.get("Accept").unwrap(), "application/json");
        assert!(headers
            .get("User-Agent")
            .is_some_and(|v| v.starts_with("codehealth-mcp/")));
    }

    #[tokio::test]
    async fn get_latest_analysis_id_success() {
        let _g = lock_api_env("tok");
        let mock =
            MockHttpClient::always(HttpResponse::ok(r#"{"id":37888,"name":"latest analysis"}"#));
        let id = get_latest_analysis_id(147, &mock).await.unwrap();
        assert_eq!(id, 37888);
        cleanup_api_env();
    }

    #[tokio::test]
    async fn get_latest_analysis_id_missing_id_field() {
        let _g = lock_api_env("tok");
        let mock = MockHttpClient::always(HttpResponse::ok(r#"{"name":"no id here"}"#));
        let err = get_latest_analysis_id(147, &mock).await.unwrap_err();
        match err {
            ApiError::Transport(msg) => assert!(msg.contains("Missing 'id'")),
            other => panic!("Expected Transport error, got {other:?}"),
        }
        cleanup_api_env();
    }

    #[tokio::test]
    async fn get_latest_analysis_id_api_error() {
        let _g = lock_api_env("tok");
        let mock = MockHttpClient::new(vec![HttpResponse::error(500, "Server Error")]);
        assert!(get_latest_analysis_id(147, &mock).await.is_err());
        cleanup_api_env();
    }
}
