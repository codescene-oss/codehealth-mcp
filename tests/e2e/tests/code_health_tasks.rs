//! End-to-end tests of `list_code_health_tasks`: the MCP server runs the real
//! embedded `cs objectives`, which reads Policies, Targets and Goals from a fake
//! CodeScene API and evaluates the Goals against the files of a local repository.
//!
//! The license check still goes to CodeScene with `CS_ACCESS_TOKEN`, as for the
//! other CLI tools. Only the objectives API is faked, via `CS_CLOUD_REBORN_API_URL`.
//! The fixtures under `tests/fixtures/objectives` were recorded from a CodeScene
//! on-prem instance; `{{repo}}` stands for the name of the repository directory.

use super::fake_http_server::FakeHttpServer;
use super::*;

const TIMEOUT: Duration = Duration::from_secs(120);
const UNSUPPORTED_CLI: &str = "may not support `cs objectives`";

fn fixture(name: &str) -> &'static str {
    match name {
        "policies" => include_str!("../../fixtures/objectives/policies.json"),
        "targets" => include_str!("../../fixtures/objectives/targets.json"),
        "goals" => include_str!("../../fixtures/objectives/goals.json"),
        "projects" => include_str!("../../fixtures/objectives/projects.json"),
        "areas" => include_str!("../../fixtures/objectives/areas.json"),
        "policy-1-latest" => include_str!("../../fixtures/objectives/policy-1-latest.json"),
        "target-1-latest" => include_str!("../../fixtures/objectives/target-1-latest.json"),
        "goal-1-latest" => include_str!("../../fixtures/objectives/goal-1-latest.json"),
        "goal-2-latest" => include_str!("../../fixtures/objectives/goal-2-latest.json"),
        "goal-3-latest" => include_str!("../../fixtures/objectives/goal-3-latest.json"),
        "goal-4-latest" => include_str!("../../fixtures/objectives/goal-4-latest.json"),
        "goal-5-latest" => include_str!("../../fixtures/objectives/goal-5-latest.json"),
        other => panic!("no objectives fixture {other}"),
    }
}

/// The fixture served for `path`, without its query string, else None.
fn fixture_for(path: &str) -> Option<&'static str> {
    let path = path.split('?').next().unwrap_or(path);
    let name = match path {
        "/api/policies" => "policies",
        "/api/targets" => "targets",
        "/api/goals" => "goals",
        "/api/analytics/projects" => "projects",
        "/api/analytics/areas" => "areas",
        "/api/policies/1/evaluations/latest" => "policy-1-latest",
        "/api/targets/1/evaluations/latest" => "target-1-latest",
        "/api/goals/1/evaluations/latest" => "goal-1-latest",
        "/api/goals/2/evaluations/latest" => "goal-2-latest",
        "/api/goals/3/evaluations/latest" => "goal-3-latest",
        "/api/goals/4/evaluations/latest" => "goal-4-latest",
        "/api/goals/5/evaluations/latest" => "goal-5-latest",
        _ => return None,
    };
    Some(fixture(name))
}

/// The name `cs` sees for the repository: its directory, which Docker mounts at `/mount/`.
fn repo_name(repo_dir: &Path) -> String {
    if is_docker() {
        return "mount".to_string();
    }
    repo_dir
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default()
}

/// A fake objectives API serving the fixtures, with `off_paths` answering 404 as
/// for a user without the feature.
fn objectives_server(repo_name: String, off_paths: &'static [&'static str]) -> FakeHttpServer {
    FakeHttpServer::start(move |request| {
        let path = request.path.split('?').next().unwrap_or(&request.path);
        if off_paths.contains(&path) {
            return (404, r#"{"error":"Not found"}"#.to_string());
        }
        match fixture_for(&request.path) {
            Some(body) => (200, body.replace("{{repo}}", &repo_name)),
            None => (404, r#"{"error":"Not found"}"#.to_string()),
        }
    })
}

struct TasksRun {
    result: Option<serde_json::Value>,
    text: String,
    server: FakeHttpServer,
    _tmp: tempfile::TempDir,
}

fn set_env(env: &mut Vec<(String, String)>, key: &str, value: &str) {
    env.retain(|(existing, _)| existing != key);
    env.push((key.to_string(), value.to_string()));
}

/// Calls `list_code_health_tasks` with `arguments`, beyond the repository path, against
/// a fake objectives API, with `default_project` as CS_DEFAULT_PROJECT_ID when given.
fn run_tasks(
    arguments: serde_json::Value,
    default_project: Option<&str>,
    off_paths: &'static [&'static str],
) -> TasksRun {
    let (command, mut env, repo_dir, tmp) = setup();
    let server = objectives_server(repo_name(&repo_dir), off_paths);
    set_env(
        &mut env,
        "CS_CLOUD_REBORN_API_URL",
        &format!("{}/api", server.url()),
    );
    set_env(&mut env, "CS_DISABLE_VERSION_CHECK", "1");
    set_env(&mut env, "CS_DISABLE_TRACKING", "1");
    env.retain(|(k, _)| k != "CS_ONPREM_URL" && k != "CS_DEFAULT_PROJECT_ID");
    if let Some(id) = default_project {
        set_env(&mut env, "CS_DEFAULT_PROJECT_ID", id);
    }

    let mut client = make_client(&command, &env, &repo_dir);
    assert!(client.start(), "Server should start");
    client.initialize().expect("Initialize should succeed");

    let mut args = json!({"git_repository_path": repo_dir.to_string_lossy()});
    args.as_object_mut()
        .unwrap()
        .extend(arguments.as_object().cloned().unwrap_or_default());
    let response = client
        .call_tool("list_code_health_tasks", args, TIMEOUT)
        .expect("list_code_health_tasks call should succeed");
    let text = extract_result_text(&response);
    let result = text
        .find('{')
        .and_then(|start| serde_json::from_str(&text[start..]).ok());
    TasksRun {
        result,
        text,
        server,
        _tmp: tmp,
    }
}

/// The parsed result, or None when the embedded CLI predates `cs objectives`, which
/// is reported and skipped until the pinned CLI includes it.
fn tasks_result(run: &TasksRun) -> Option<&serde_json::Value> {
    if run.text.contains(UNSUPPORTED_CLI) {
        eprintln!("  SKIP: the embedded cs CLI does not support `cs objectives` yet");
        return None;
    }
    Some(
        run.result
            .as_ref()
            .unwrap_or_else(|| panic!("Expected a JSON result, got: {}", run.text)),
    )
}

fn group_of<'a>(result: &'a serde_json::Value, kind: &str) -> &'a serde_json::Value {
    result["groups"]
        .as_array()
        .expect("groups")
        .iter()
        .find(|g| g["parent"]["kind"] == kind)
        .unwrap_or_else(|| panic!("no {kind} group in {result}"))
}

fn task<'a>(group: &'a serde_json::Value, id: i64) -> &'a serde_json::Value {
    group["tasks"]
        .as_array()
        .expect("tasks")
        .iter()
        .find(|t| t["id"] == id)
        .unwrap_or_else(|| panic!("no Task {id} in {group}"))
}

/// The Policy and the Target come with their Tasks, each evaluated against the checkout.
pub fn test_lists_policies_targets_and_tasks() {
    let run = run_tasks(json!({"project_id": 1}), None, &[]);
    let Some(result) = tasks_result(&run) else {
        return;
    };

    assert_eq!(result["state"], "ok", "{result}");
    assert_eq!(result["project"]["id"], "1");
    assert_eq!(result["summary"]["tasks"], 5, "{result}");

    let policy = group_of(result, "Policy");
    assert_eq!(policy["parent"]["title"], "Average Code Health ≥ 9.0");
    assert_eq!(policy["parent"]["in_your_checkout"], "CodeScene only");
    assert_eq!(policy["parent"]["at_codescene"], "Violated at CodeScene");
    let satisfied = task(policy, 5);
    assert_eq!(satisfied["status"], "satisfied", "{satisfied}");
    assert_eq!(satisfied["in_your_checkout"], "Satisfied in your checkout");
    assert_eq!(satisfied["files"][0]["path"], "src/utils/calculator.py");
    assert_eq!(satisfied["files"][0]["needs"], 9.0);

    let target = group_of(result, "Target");
    assert_eq!(target["parent"]["title"], "Hotspot Code Health ≥ 8.0");
    assert_eq!(target["progress"]["tasks"], 4, "{target}");
    let file_task = task(target, 4);
    assert_eq!(file_task["status"], "violated", "{file_task}");
    assert_eq!(file_task["in_your_checkout"], "Violated in your checkout");
    let file = &file_task["files"][0];
    assert_eq!(file["path"], "src/services/order_processor.py");
    assert_eq!(file["needs"], 9.0);
    assert!(file["now"].as_f64().expect("now") < 9.0, "{file}");

    for id in 1..=3 {
        let recommendation = task(target, id);
        assert_eq!(
            recommendation["recommendation"]["function"],
            "process_order"
        );
        let label = recommendation["in_your_checkout"].as_str().unwrap_or("");
        assert!(
            ["Still present in your checkout", "Fixed in your checkout"].contains(&label),
            "unexpected local result of Task {id}: {recommendation}"
        );
    }
    assert!(result["next_steps"].is_string());
}

/// With task_id, only that Task and its parent are returned.
pub fn test_task_id_narrows_to_one_task() {
    let run = run_tasks(json!({"project_id": 1, "task_id": 4}), None, &[]);
    let Some(result) = tasks_result(&run) else {
        return;
    };

    let groups = result["groups"].as_array().expect("groups");
    assert_eq!(groups.len(), 1, "{result}");
    assert_eq!(groups[0]["parent"]["kind"], "Target");
    assert_eq!(groups[0]["tasks"].as_array().map(Vec::len), Some(1));
    assert_eq!(groups[0]["tasks"][0]["id"], 4);
}

/// Without project_id, default_project_id selects the project.
pub fn test_default_project_id_selects_the_project() {
    let run = run_tasks(json!({}), Some("1"), &[]);
    let Some(result) = tasks_result(&run) else {
        return;
    };

    assert_eq!(result["state"], "ok", "{result}");
    assert_eq!(result["summary"]["tasks"], 5);
}

/// A project the user cannot see explains why there are no tasks.
pub fn test_unknown_project_has_no_tasks() {
    let run = run_tasks(json!({"project_id": 999}), None, &[]);
    let Some(result) = tasks_result(&run) else {
        return;
    };

    assert_eq!(result["state"], "no-project", "{result}");
    assert!(result["message"]
        .as_str()
        .unwrap_or("")
        .contains("not linked to a CodeScene project"));
    assert_eq!(result["groups"], json!([]));
}

/// When CodeScene refuses every kind, the feature is off for the account.
pub fn test_feature_off_is_reported() {
    let run = run_tasks(
        json!({"project_id": 1}),
        None,
        &["/api/policies", "/api/targets", "/api/goals"],
    );
    let Some(result) = tasks_result(&run) else {
        return;
    };

    assert_eq!(result["state"], "off", "{result}");
    assert_eq!(
        result["message"],
        "Policies, Targets and Goals are not enabled for this CodeScene account."
    );
}

/// The objectives are read from the configured API with the access token.
pub fn test_reads_the_objectives_api_with_the_token() {
    let run = run_tasks(json!({"project_id": 1}), None, &[]);
    if tasks_result(&run).is_none() {
        return;
    }

    let requests = run.server.get_requests();
    let goals = requests
        .iter()
        .find(|r| r.method == "GET" && r.path.starts_with("/api/goals?"))
        .expect("the Goals are listed");
    let auth = goals
        .headers
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case("authorization"))
        .map(|(_, v)| v.as_str())
        .unwrap_or("");
    assert!(auth.starts_with("Bearer "), "authorization: {auth}");
}
