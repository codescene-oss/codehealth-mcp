//! Proxy credentials must be sent on the first CONNECT by MCP, its real CLI,
//! and the CLI's OAuth helper. The proxy drops unauthenticated connections.

use super::fake_https_server::{CapturedRequest, FakeHttpsServer, PROXY_ORIGIN};
use super::*;
use std::path::PathBuf;

pub(super) const PROXY_AUTHORIZATION: &str = "Basic cHJveHktdXNlcjpwcm94eS1wYXNz";
const ACCESS_TOKEN: &str = "test-access-token";
const LICENSE_PATH: &str = "/api/v2/tool-license/cli";
const TOKEN_PATH: &str = "/oauth2/token";
const TOOL_TIMEOUT: Duration = Duration::from_secs(60);

struct ProxyFixture {
    client: MCPClient,
    origin: FakeHttpsServer,
    repo_dir: PathBuf,
    _tmp: tempfile::TempDir,
}

impl ProxyFixture {
    fn start(access_token: Option<&str>) -> Self {
        let backend = create_backend(find_or_build_executable());
        let tmp = create_temp_dir("cs_mcp_proxy_").expect("create temp dir");
        let repo = create_git_repo(tmp.path(), &get_sample_files()).expect("create git repo");
        let origin = FakeHttpsServer::start_connect_proxy(&repo, PROXY_AUTHORIZATION, mock_origin);
        let mut env = backend.get_env(&base_env(), &repo);
        env.retain(|key, _| !is_overridden(key));
        env.extend([
            ("CS_ONPREM_URL".into(), format!("https://{PROXY_ORIGIN}")),
            ("CS_DISABLE_TRACKING".into(), "1".into()),
            (
                "REQUESTS_CA_BUNDLE".into(),
                docker_ca_bundle(&origin.certs.ca_cert_path, &repo),
            ),
            ("HTTPS_PROXY".into(), proxy_url(&origin)),
        ]);
        if let Some(token) = access_token {
            env.insert("CS_ACCESS_TOKEN".into(), token.into());
        }
        let mut env: Vec<_> = env.into_iter().collect();
        use_isolated_config_dir(&mut env, &repo, ".proxy-test-config");
        let mut client = make_client(&backend.get_command(&repo), &env, &repo);
        assert!(client.start(), "MCP server should start");
        client.initialize().expect("initialize MCP client");
        Self {
            client,
            origin,
            repo_dir: repo,
            _tmp: tmp,
        }
    }

    fn call(&mut self, tool: &str, params: serde_json::Value) -> String {
        let response = self
            .client
            .call_tool(tool, params, TOOL_TIMEOUT)
            .expect("MCP tool call should return");
        extract_result_text(&response)
    }

    fn assert_origin_request(&self, method: &str, path: &str, authorization: Option<&str>) {
        let requests = self.origin.get_requests();
        let request = requests
            .iter()
            .find(|r| r.method == method && r.path.split('?').next() == Some(path))
            .unwrap_or_else(|| {
                panic!(
                    "expected a tunneled {method} {path}; got {:?}",
                    requests
                        .iter()
                        .map(|r| (&r.method, &r.path))
                        .collect::<Vec<_>>()
                )
            });
        assert_eq!(header(request, "Authorization"), authorization);
        assert_eq!(header(request, "Proxy-Authorization"), None);
    }
}

pub(super) fn proxy_url(proxy: &FakeHttpsServer) -> String {
    format!(
        "http://proxy-user:proxy-pass@{}:{}",
        fake_server_url_host(),
        proxy.port()
    )
}

impl Drop for ProxyFixture {
    fn drop(&mut self) {
        self.origin.shutdown();
    }
}

fn is_overridden(key: &str) -> bool {
    [
        "CS_ACCESS_TOKEN",
        "CS_CLI_PATH",
        "CS_CERTS",
        "HTTPS_PROXY",
        "HTTP_PROXY",
        "ALL_PROXY",
        "NO_PROXY",
    ]
    .iter()
    .any(|name| key.eq_ignore_ascii_case(name))
}

fn mock_origin(request: &CapturedRequest) -> (u16, String) {
    match request.path.split('?').next().unwrap_or_default() {
        "/api/v2/projects" if request.path.contains("page=1") => {
            (200, r#"[{"id":1,"name":"Project through proxy"}]"#.into())
        }
        "/api/v2/projects" => (200, "[]".into()),
        LICENSE_PATH => (200, r#"{"license":"invalid"}"#.into()),
        _ => (404, "{}".into()),
    }
}

fn header<'a>(request: &'a CapturedRequest, name: &str) -> Option<&'a str> {
    request
        .headers
        .iter()
        .find(|(key, _)| key.eq_ignore_ascii_case(name))
        .map(|(_, value)| value.as_str())
}

pub fn test_authenticated_proxy_mcp_api() {
    let mut fixture = ProxyFixture::start(Some(ACCESS_TOKEN));
    let result = fixture.call("select_project", json!({}));
    assert!(result.contains("Project through proxy"), "{result}");
    fixture.assert_origin_request("GET", "/api/v2/projects", Some("Bearer test-access-token"));
}

pub fn test_authenticated_proxy_cli_license() {
    let mut fixture = ProxyFixture::start(Some(ACCESS_TOKEN));
    let path = fixture.repo_dir.join("src/utils/calculator.py");
    let result = fixture.call("code_health_score", json!({"file_path": path}));
    assert!(result.contains("License validation failed"), "{result}");
    fixture.assert_origin_request("POST", LICENSE_PATH, Some("Bearer test-access-token"));
}

pub fn test_authenticated_proxy_oauth_discovery() {
    if is_docker() {
        return skip_if_docker("OAuth login is not available in Docker");
    }
    let mut fixture = ProxyFixture::start(None);
    let result = fixture.call("login", json!({}));
    assert!(
        result.contains("Login failed"),
        "missing OAuth routes should not log in: {result}"
    );
    fixture.assert_origin_request("POST", TOKEN_PATH, None);
}
