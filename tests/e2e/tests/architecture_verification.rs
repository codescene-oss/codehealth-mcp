//! Exercises Architecture Verification through MCP stdio and the authenticated HTTP API.
//! The local HTTPS fixture models the routes and kebab-case data used by the page.

use super::fake_https_server::{CapturedRequest, FakeHttpsServer};
use super::*;
use serde_json::Value;

const GRAPH: &str = "get_architecture_verification";
const ADL: &str = "generate_architecture_adl";
const EVIDENCE: &str = "get_architecture_edge_evidence";
const HISTORY: &str = "get_architecture_verification_history";
const SPEC: &str = "get_architecture_adl_spec";
const API: &str = "/api/projects/42/analyses/9/experimental/architecture-verification";
const TIMEOUT: Duration = Duration::from_secs(30);

fn with_api(test: impl FnOnce(&mut MCPClient)) {
    let (command, env, repo, tmp) = setup();
    let api = FakeHttpsServer::start(tmp.path(), respond);
    let mut env: std::collections::HashMap<_, _> = env.into_iter().collect();
    env.extend([
        ("CS_FLAG_ARCH_VERIF".into(), "true".into()),
        ("CS_ACCESS_TOKEN".into(), "architecture-test-token".into()),
        ("CS_ONPREM_URL".into(), api.url()),
        ("CS_DISABLE_TRACKING".into(), "1".into()),
        ("CS_DISABLE_VERSION_CHECK".into(), "1".into()),
        (
            "REQUESTS_CA_BUNDLE".into(),
            docker_ca_bundle(&api.certs.ca_cert_path, &repo),
        ),
    ]);
    let mut client = make_client(&command, &env.into_iter().collect::<Vec<_>>(), &repo);
    assert!(client.start());
    client.initialize().expect("initialize MCP");
    test(&mut client);
    api.shutdown();
}

pub fn test_architecture_verification_requires_opt_in() {
    let (command, env, repo, _tmp) = setup();
    for flag in [None, Some("false")] {
        let mut env = env.clone();
        env.push((
            "CS_ENABLED_TOOLS".into(),
            [GRAPH, ADL, EVIDENCE, HISTORY, SPEC].join(","),
        ));
        env.extend(flag.map(|value| ("CS_FLAG_ARCH_VERIF".into(), value.into())));
        let mut client = make_client(&command, &env, &repo);
        assert!(client.start());
        client.initialize().expect("initialize MCP");

        let listing = client
            .send_request("tools/list", json!({}), TIMEOUT)
            .unwrap();
        let tools = listing["result"]["tools"].as_array().unwrap();
        for name in [GRAPH, ADL, EVIDENCE, HISTORY, SPEC] {
            assert!(
                !tools.iter().any(|tool| tool["name"] == name),
                "{name} listed with {flag:?}"
            );
            let response = tool(&mut client, name, json!({"project_id":42}));
            assert!(
                response.get("error").is_some() || response["result"]["isError"] == true,
                "{name}: {response}"
            );
        }

        let config = tool(&mut client, "get_config", json!({"key":"enabled_tools"}));
        let settings: Value = serde_json::from_str(&extract_result_text(&config)).unwrap();
        let available = settings["available_tools"].as_array().unwrap();
        assert!(!available
            .iter()
            .any(|name| [GRAPH, ADL, EVIDENCE, HISTORY, SPEC]
                .iter()
                .any(|tool| name == *tool)));
    }
}

fn respond(request: &CapturedRequest) -> (u16, String) {
    let authenticated = request.headers.iter().any(|(name, value)| {
        name.eq_ignore_ascii_case("authorization") && value == "Bearer architecture-test-token"
    });
    if request.method != "GET" || !authenticated {
        return (
            403,
            json!({"error":"Expected authenticated GET"}).to_string(),
        );
    }
    let path = request.path.as_str();
    if path == "/api/v2/projects/42/analyses/latest" {
        return (200, json!({"id":9}).to_string());
    }
    let (status, data) = match path.strip_prefix(API) {
        Some("") => (200, adl_graph()),
        Some("?scope=physical%3Aroot") => (200, folder_graph("physical:root")),
        Some("?scope=physical%3Ad%3Asrc%2Fapp") => (200, folder_graph("physical:d:src/app")),
        Some("/adl?scope=physical%3Ad%3Asrc%2Fapp&include=s-0123456789%2Cs-abcdef0123") => (
            200,
            json!({"adl":"ADL VERSION 1.1\nDEFINE SYSTEM App AS .\n"}),
        ),
        Some("/evidence?scope=e1&source=e2&target=e3") => (
            200,
            json!({"total":1,"truncated?":false,"groups":[{"source-type":"App"}]}),
        ),
        Some("/history") => (
            200,
            json!({"previous-analysis":8,"new-violations":[{"id":"v1"}],"resolved-violations":[]}),
        ),
        Some("/adl-spec") => (200, json!({"latest":"1.1","constructs":[]})),
        Some("?scope=outdated") => (
            409,
            json!({"error":"Outdated architecture artifacts","hint":"Run a new analysis of the project."}),
        ),
        Some("?scope=oauth") => (
            403,
            json!({"error":"Forbidden access, missing scopes: #{\"restapi.read\"}"}),
        ),
        _ => (
            404,
            json!({"error":"No architecture for this analysis","path":path}),
        ),
    };
    (status, data.to_string())
}

fn adl_graph() -> Value {
    json!({
        "mode":"repository", "status":"violated", "scope":{"id":"e1"},
        "elements":[{"id":"e2", "label":"App"}, {"id":"e3", "label":"Lib"}],
        "edges":[{"source-id":"e2", "target-id":"e3", "status":"violation"}],
        "expected-missing":[{"source-id":"e3", "target-id":"e2", "rule-id":"r2"}],
        "violations":[{"id":"v1", "rule-id":"r1"}]
    })
}

fn folder_graph(scope: &str) -> Value {
    json!({
        "mode":"repository", "status":"violated", "scope":{"id":scope},
        "elements":[{"id":"physical:d:src/app", "label":"src/app", "drillable?":true}],
        "edges":[]
    })
}

fn tool(client: &mut MCPClient, name: &str, args: Value) -> Value {
    client
        .call_tool(name, args, TIMEOUT)
        .unwrap_or_else(|error| panic!("{name}: {error}"))
}

fn success(client: &mut MCPClient, name: &str, args: Value) -> Value {
    let response = tool(client, name, args);
    assert_ne!(response["result"]["isError"], true, "{response}");
    let payload: Value =
        serde_json::from_str(&extract_result_text(&response)).expect("JSON response body");
    assert_eq!(response["result"]["structuredContent"], payload);
    payload
}

pub fn test_architecture_verification_diagrams() {
    with_api(|client| {
        let adl = success(client, GRAPH, json!({"project_id":42}));
        assert_eq!(adl["analysis_id"], 9);
        assert_eq!(adl["data"]["violations"][0]["id"], "v1");
        let diagram = adl["mermaid"].as_str().unwrap();
        assert!(diagram.starts_with("flowchart LR\n"));
        assert!(diagram.contains("n0 -->|violation| n1"));
        assert!(diagram.contains("n1 -. expected but missing .-> n0"));

        let folder = success(
            client,
            GRAPH,
            json!({"project_id":42,"analysis_id":9,"view":"folder"}),
        );
        assert_eq!(folder["data"]["scope"]["id"], "physical:root");
        assert!(folder["mermaid"].as_str().unwrap().contains("src/app"));

        let scope = &folder["data"]["elements"][0]["id"];
        let nested = success(
            client,
            GRAPH,
            json!({"project_id":42,"analysis_id":9,"scope":scope}),
        );
        assert_eq!(&nested["data"]["scope"]["id"], scope);
    });
}

pub fn test_architecture_verification_adl_and_details() {
    with_api(|client| {
        let adl = success(
            client,
            ADL,
            json!({
                "project_id":42,"analysis_id":9,"scope":"physical:d:src/app",
                "include_suggestions":["s-0123456789","s-abcdef0123"]
            }),
        );
        assert_eq!(
            adl["data"]["adl"],
            "ADL VERSION 1.1\nDEFINE SYSTEM App AS .\n"
        );

        let evidence = success(
            client,
            EVIDENCE,
            json!({"project_id":42,"analysis_id":9,"scope":"e1","source":"e2","target":"e3"}),
        );
        assert_eq!(evidence["data"]["total"], 1);
        assert_eq!(evidence["data"]["groups"][0]["source-type"], "App");

        let history = success(client, HISTORY, json!({"project_id":42,"analysis_id":9}));
        assert_eq!(history["data"]["previous-analysis"], 8);
        assert_eq!(history["data"]["new-violations"][0]["id"], "v1");

        let spec = success(client, SPEC, json!({"project_id":42,"analysis_id":9}));
        assert_eq!(spec["data"]["latest"], "1.1");
    });
}

pub fn test_architecture_verification_reports_api_errors() {
    with_api(|client| {
        let conflict = tool(
            client,
            GRAPH,
            json!({"project_id":42,"analysis_id":9,"scope":"outdated"}),
        );
        assert_eq!(conflict["result"]["isError"], true);
        assert!(extract_result_text(&conflict).contains("Run a new analysis of the project."));

        let missing = tool(client, GRAPH, json!({"project_id":42,"analysis_id":10}));
        assert_eq!(missing["result"]["isError"], true);
        assert!(extract_result_text(&missing).contains("No architecture for this analysis"));

        let scope = tool(
            client,
            GRAPH,
            json!({"project_id":42,"analysis_id":9,"scope":"oauth"}),
        );
        assert_eq!(scope["result"]["isError"], true);
        assert!(extract_result_text(&scope).contains("Personal Access Token"));
    });
}
