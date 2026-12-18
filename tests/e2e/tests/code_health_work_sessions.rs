//! Work-session API wiring and default-off discovery, through real MCP requests.
//! Uses a dummy PAT and a local API; no CodeScene account or CLI license is needed.
use super::fake_http_server::{CapturedRequest, FakeHttpServer};
use super::*;

const TIMEOUT: Duration = Duration::from_secs(30);
const TOOLS: &[&str] = &[
    "list_code_health_tasks",
    "list_code_health_work_sessions",
    "start_code_health_work_session",
    "heartbeat_code_health_work_session",
];

fn set_env(env: &mut Vec<(String, String)>, key: &str, value: &str) {
    env.retain(|(existing, _)| existing != key);
    env.push((key.into(), value.into()));
}

fn api_response(request: &CapturedRequest) -> (u16, String) {
    let session = json!({"id":9,"goalId":4,"actorDisplayName":"Ada", "state":"active",
        "startedAt":"2030-01-01T00:00:00Z", "expiresAt":"2030-01-01T00:02:00Z"});
    match (request.method.as_str(), request.path.as_str()) {
        ("POST", "/api/goals/4/work-sessions") => (201, session.to_string()),
        ("PUT", "/api/goals/4/work-sessions/9/heartbeat") => (200, session.to_string()),
        ("GET", "/api/goal-work-sessions?goalId=4&goalId=5") => {
            (200, json!({"workSessions":[session]}).to_string())
        }
        _ => (404, "{}".into()),
    }
}

fn tools(client: &mut MCPClient) -> Vec<serde_json::Value> {
    client
        .send_request("tools/list", json!({}), TIMEOUT)
        .expect("tools/list")["result"]["tools"]
        .as_array()
        .expect("tools array")
        .clone()
}

fn session_call(client: &mut MCPClient, tool: &str, args: serde_json::Value) -> serde_json::Value {
    let response = client
        .call_tool(tool, args, TIMEOUT)
        .expect("session tool response");
    assert_ne!(response["result"]["isError"], true, "{response}");
    serde_json::from_str(&extract_result_text(&response)).expect("session JSON")
}

pub fn test_work_sessions_opt_in_lifecycle() {
    let (command, mut env, repo, _tmp) = setup();
    let api = FakeHttpServer::start(api_response);
    set_env(&mut env, "CS_ACCESS_TOKEN", "test-work-session-pat");
    set_env(&mut env, "CS_FLAG_OBJECTIVES", "true");
    set_env(
        &mut env,
        "CS_CLOUD_REBORN_API_URL",
        &format!("{}/api", api.url()),
    );
    set_env(&mut env, "CS_DISABLE_TRACKING", "1");
    env.retain(|(key, _)| !matches!(key.as_str(), "CS_ONPREM_URL" | "CS_ENABLED_TOOLS"));
    let mut client = make_client(&command, &env, &repo);
    assert!(client.start());
    let initialized = client.initialize().expect("initialize");
    assert!(initialized["result"]["instructions"]
        .as_str()
        .unwrap()
        .contains(TOOLS[1]));
    let tools = tools(&mut client);
    assert_session_annotations(&tools);
    assert_eq!(
        session_call(&mut client, TOOLS[2], json!({"task_id":4}))["id"],
        9
    );
    assert_eq!(
        session_call(&mut client, TOOLS[3], json!({"task_id":4,"session_id":9}))["goalId"],
        4
    );
    assert_eq!(
        session_call(&mut client, TOOLS[1], json!({"task_ids":[4,5]}))["workSessions"][0]
            ["actorDisplayName"],
        "Ada"
    );
    let requests = api.get_requests();
    assert_eq!(
        requests.len(),
        3,
        "only explicit calls, no background heartbeat"
    );
    for request in &requests {
        assert!(request
            .headers
            .iter()
            .any(|(key, value)| key.eq_ignore_ascii_case("authorization")
                && value == "Bearer test-work-session-pat"));
        assert_eq!(
            request.body,
            if request.method == "GET" { "" } else { "{}" }
        );
    }
}

fn assert_session_annotations(tools: &[serde_json::Value]) {
    for (name, read_only) in [(TOOLS[1], true), (TOOLS[2], false), (TOOLS[3], false)] {
        let tool = tools
            .iter()
            .find(|tool| tool["name"] == name)
            .expect("registered tool");
        assert_eq!(tool["annotations"]["readOnlyHint"], read_only, "{name}");
    }
}

pub fn test_work_sessions_hidden_by_default() {
    let (command, mut env, repo, _tmp) = setup();
    set_env(&mut env, "CS_ACCESS_TOKEN", "test-work-session-pat");
    set_env(&mut env, "CS_DISABLE_TRACKING", "1");
    env.retain(|(key, _)| key != "CS_FLAG_OBJECTIVES" && key != "CS_ONPREM_URL");
    let mut client = make_client(&command, &env, &repo);
    assert!(client.start());
    let initialized = client.initialize().expect("initialize");
    let instructions = initialized["result"]["instructions"].as_str().unwrap();
    let tools = tools(&mut client);
    for name in TOOLS {
        assert!(!instructions.contains(name));
        assert!(!tools.iter().any(|tool| tool["name"] == *name));
        let response = client
            .call_tool(name, json!({}), TIMEOUT)
            .expect("MCP response");
        assert!(
            response.get("error").is_some() || response["result"]["isError"] == true,
            "{response}"
        );
    }
    assert!(!serde_json::to_string(&tools).unwrap().contains("Tasks:"));
}
