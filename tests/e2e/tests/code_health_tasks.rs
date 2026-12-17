//! End-to-end tests of Code Health tasks: `list_code_health_tasks`, and the `tasks` of
//! `code_health_review`, `pre_commit_code_health_safeguard` and `analyze_change_set`.
//! The MCP server runs the real embedded `cs objectives`, which reads Policies,
//! Targets and Goals from a fake CodeScene API and evaluates the Goals against the
//! files of a local repository.
//!
//! The license check still goes to CodeScene with `CS_ACCESS_TOKEN`, as for the
//! other CLI tools. Only the objectives API is faked, via `CS_CLOUD_REBORN_API_URL`.
//! The fixtures under `tests/fixtures/objectives` were recorded from a CodeScene
//! on-prem instance; `{{repo}}` stands for the name of the repository directory.

use super::fake_http_server::FakeHttpServer;
use super::*;

const TIMEOUT: Duration = Duration::from_secs(120);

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

/// An MCP server over the sample repository, reading a fake objectives API, with
/// `default_project` as CS_DEFAULT_PROJECT_ID when given.
struct TasksEnv {
    client: MCPClient,
    repo_dir: std::path::PathBuf,
    server: FakeHttpServer,
    tmp: tempfile::TempDir,
}

fn start_env(default_project: Option<&str>, off_paths: &'static [&'static str]) -> TasksEnv {
    let (command, mut env, repo_dir, tmp) = setup();
    let server = objectives_server(repo_name(&repo_dir), off_paths);
    set_env(
        &mut env,
        "CS_CLOUD_REBORN_API_URL",
        &format!("{}/api", server.url()),
    );
    set_env(&mut env, "CS_DISABLE_VERSION_CHECK", "1");
    set_env(&mut env, "CS_DISABLE_TRACKING", "1");
    set_env(&mut env, "CS_FLAG_OBJECTIVES", "true");
    env.retain(|(k, _)| k != "CS_ONPREM_URL" && k != "CS_DEFAULT_PROJECT_ID");
    if let Some(id) = default_project {
        set_env(&mut env, "CS_DEFAULT_PROJECT_ID", id);
    }
    let mut client = make_client(&command, &env, &repo_dir);
    assert!(client.start(), "Server should start");
    client.initialize().expect("Initialize should succeed");
    TasksEnv {
        client,
        repo_dir,
        server,
        tmp,
    }
}

/// The text `tool` answers to `arguments`, and its JSON when it has any.
fn call(
    env: &mut TasksEnv,
    tool: &str,
    arguments: serde_json::Value,
) -> (String, Option<serde_json::Value>) {
    let response = env
        .client
        .call_tool(tool, arguments, TIMEOUT)
        .unwrap_or_else(|e| panic!("{tool} call should succeed: {e:?}"));
    let text = extract_result_text(&response);
    let json = text
        .find('{')
        .and_then(|start| serde_json::from_str(&text[start..]).ok());
    (text, json)
}

/// Calls `list_code_health_tasks` with `arguments`, beyond the repository path.
fn run_tasks(
    arguments: serde_json::Value,
    default_project: Option<&str>,
    off_paths: &'static [&'static str],
) -> TasksRun {
    let mut env = start_env(default_project, off_paths);
    let mut args = json!({"git_repository_path": env.repo_dir.to_string_lossy()});
    args.as_object_mut()
        .unwrap()
        .extend(arguments.as_object().cloned().unwrap_or_default());
    let (text, result) = call(&mut env, "list_code_health_tasks", args);
    TasksRun {
        result,
        text,
        server: env.server,
        _tmp: env.tmp,
    }
}

fn git(repo_dir: &Path, args: &[&str]) {
    let status = std::process::Command::new("git")
        .args(args)
        .current_dir(repo_dir)
        .status()
        .expect("git runs");
    assert!(status.success(), "git {args:?} failed");
}

fn append(repo_dir: &Path, file: &str, text: &str) {
    let path = repo_dir.join(file);
    let content = std::fs::read_to_string(&path).expect("sample file");
    std::fs::write(&path, content + text).expect("write sample file");
}

fn task_ids(result: &serde_json::Value) -> Vec<i64> {
    let mut ids: Vec<i64> = result["tasks"]["groups"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|g| g["tasks"].as_array().cloned().unwrap_or_default())
        .filter_map(|t| t["id"].as_i64())
        .collect();
    ids.sort();
    ids
}

/// A review of a file Tasks are about includes those Tasks.
pub fn test_review_includes_the_tasks_of_the_file() {
    let mut env = start_env(Some("1"), &[]);
    let file = env.repo_dir.join("src/services/order_processor.py");
    let (text, review) = call(
        &mut env,
        "code_health_review",
        json!({"file_path": file.to_string_lossy()}),
    );
    let review = review.unwrap_or_else(|| panic!("Expected a JSON review, got: {text}"));

    assert!(review["score"].is_number(), "{review}");
    assert_open_tasks_of_the_order_processor(&task_ids(&review), &review);
    assert_eq!(review["tasks"]["groups"][0]["parent"]["kind"], "Target");
}

/// The score of a file Tasks are about includes those left to fix, and a file whose
/// only Task is fixed gets the score alone.
pub fn test_score_includes_the_open_tasks_of_the_file() {
    let mut env = start_env(Some("1"), &[]);
    let file = env.repo_dir.join("src/services/order_processor.py");
    let (text, score) = call(
        &mut env,
        "code_health_score",
        json!({"file_path": file.to_string_lossy()}),
    );
    let score = score.unwrap_or_else(|| panic!("Expected a JSON score, got: {text}"));
    assert!(score["score"].is_number(), "{score}");
    assert_open_tasks_of_the_order_processor(&task_ids(&score), &score);

    let fixed = env.repo_dir.join("src/utils/calculator.py");
    let (text, score) = call(
        &mut env,
        "code_health_score",
        json!({"file_path": fixed.to_string_lossy()}),
    );
    let score = score.unwrap_or_else(|| panic!("Expected a JSON score, got: {text}"));
    assert!(score["score"].is_number(), "{score}");
    assert!(score.get("tasks").is_none(), "{score}");
}

/// The Tasks of the order processor that are left to fix: Task 4, below its threshold,
/// and those of Tasks 1 to 3 whose finding is still present. A fixed one is left out.
fn assert_open_tasks_of_the_order_processor(ids: &[i64], result: &serde_json::Value) {
    assert!(ids.contains(&4), "{result}");
    assert!(ids.iter().all(|id| (1..=4).contains(id)), "{result}");
    assert_eq!(result["tasks"]["groups"][0]["parent"]["kind"], "Target");
}

/// A review of a file no open Task is about is the plain review.
pub fn test_review_without_tasks_is_unchanged() {
    let mut env = start_env(Some("1"), &[]);
    let file = env.repo_dir.join("src/utils/calculator.py");
    let (text, review) = call(
        &mut env,
        "code_health_review",
        json!({"file_path": file.to_string_lossy()}),
    );
    let review = review.unwrap_or_else(|| panic!("Expected a JSON review, got: {text}"));

    assert!(review["score"].is_number(), "{review}");
    assert!(review.get("tasks").is_none(), "{review}");
}

/// The pre-commit safeguard includes the open Tasks of a changed file, also when its
/// Code Health did not change.
pub fn test_safeguard_includes_the_tasks_of_changed_files() {
    let mut env = start_env(Some("1"), &[]);
    append(
        &env.repo_dir,
        "src/services/order_processor.py",
        "\n# reviewed\n",
    );
    let repo = env.repo_dir.to_string_lossy().to_string();
    let (text, result) = call(
        &mut env,
        "pre_commit_code_health_safeguard",
        json!({"git_repository_path": repo}),
    );
    let result = result.unwrap_or_else(|| panic!("Expected a JSON result, got: {text}"));

    assert!(result["quality_gates"].is_string(), "{result}");
    assert_open_tasks_of_the_order_processor(&task_ids(&result), &result);
}

/// The change set analysis includes the Tasks of the files changed on the branch.
pub fn test_change_set_includes_the_tasks_of_changed_files() {
    let mut env = start_env(Some("1"), &[]);
    git(&env.repo_dir, &["checkout", "-q", "-b", "feature"]);
    append(
        &env.repo_dir,
        "src/services/order_processor.py",
        "\n# reviewed\n",
    );
    git(
        &env.repo_dir,
        &["commit", "-qam", "Touch the order processor"],
    );
    let repo = env.repo_dir.to_string_lossy().to_string();
    let (text, result) = call(
        &mut env,
        "analyze_change_set",
        json!({"git_repository_path": repo, "base_ref": "master"}),
    );
    let result = result.unwrap_or_else(|| panic!("Expected a JSON result, got: {text}"));

    assert!(result["quality_gates"].is_string(), "{result}");
    assert_open_tasks_of_the_order_processor(&task_ids(&result), &result);
}

/// The parsed result of `run`.
fn tasks_result(run: &TasksRun) -> &serde_json::Value {
    run.result
        .as_ref()
        .unwrap_or_else(|| panic!("Expected a JSON result, got: {}", run.text))
}

fn group_of<'a>(result: &'a serde_json::Value, kind: &str) -> &'a serde_json::Value {
    result["groups"]
        .as_array()
        .expect("groups")
        .iter()
        .find(|g| g["parent"]["kind"] == kind)
        .unwrap_or_else(|| panic!("no {kind} group in {result}"))
}

fn task(group: &serde_json::Value, id: i64) -> &serde_json::Value {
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
    let result = tasks_result(&run);

    assert_eq!(result["state"], "ok", "{result}");
    assert_eq!(result["project"]["id"], "1");
    assert_eq!(result["summary"]["tasks"], 5, "{result}");

    assert!(
        result["summary"]["fixed"].as_u64().unwrap_or(0) >= 1,
        "{result}"
    );
    assert!(
        result["groups"]
            .as_array()
            .expect("groups")
            .iter()
            .all(|g| g["parent"]["kind"] != "Policy"),
        "the Policy's only Task is fixed in the checkout, so the Policy is left out: {result}"
    );

    let target = group_of(result, "Target");
    assert_eq!(target["parent"]["title"], "Hotspot Code Health ≥ 8.0");
    assert_eq!(target["progress"]["tasks"], 4, "{target}");
    assert!(target["tasks"]
        .as_array()
        .expect("tasks")
        .iter()
        .all(|t| t["status"] != "satisfied"));
    let file_task = task(target, 4);
    assert_eq!(file_task["status"], "violated", "{file_task}");
    assert_eq!(file_task["in_your_checkout"], "Violated in your checkout");
    let file = &file_task["files"][0];
    assert_eq!(file["path"], "src/services/order_processor.py");
    assert_eq!(file["needs"], 9.0);
    assert!(file["now"].as_f64().expect("now") < 9.0, "{file}");

    for recommendation in target["tasks"].as_array().expect("tasks") {
        if recommendation["id"] != 4 {
            assert_eq!(
                recommendation["in_your_checkout"], "Still present in your checkout",
                "{recommendation}"
            );
            assert_eq!(
                recommendation["recommendation"]["function"],
                "process_order"
            );
        }
    }
    assert!(result["next_steps"].is_string());
}

/// With task_id, only that Task and its parent are returned.
pub fn test_task_id_narrows_to_one_task() {
    let run = run_tasks(json!({"project_id": 1, "task_id": 4}), None, &[]);
    let result = tasks_result(&run);

    let groups = result["groups"].as_array().expect("groups");
    assert_eq!(groups.len(), 1, "{result}");
    assert_eq!(groups[0]["parent"]["kind"], "Target");
    assert_eq!(groups[0]["tasks"].as_array().map(Vec::len), Some(1));
    assert_eq!(groups[0]["tasks"][0]["id"], 4);
}

/// With task_id, a Task fixed in the checkout is shown, to confirm the fix.
pub fn test_task_id_shows_a_fixed_task() {
    let run = run_tasks(json!({"project_id": 1, "task_id": 5}), None, &[]);
    let result = tasks_result(&run);

    let policy = group_of(result, "Policy");
    let satisfied = task(policy, 5);
    assert_eq!(satisfied["in_your_checkout"], "Satisfied in your checkout");
    assert_eq!(satisfied["files"][0]["path"], "src/utils/calculator.py");
    assert_eq!(satisfied["files"][0]["needs"], 9.0);
}

/// Without project_id, default_project_id selects the project.
pub fn test_default_project_id_selects_the_project() {
    let run = run_tasks(json!({}), Some("1"), &[]);
    let result = tasks_result(&run);

    assert_eq!(result["state"], "ok", "{result}");
    assert_eq!(result["summary"]["tasks"], 5);
}

/// A project the user cannot see explains why there are no tasks.
pub fn test_unknown_project_has_no_tasks() {
    let run = run_tasks(json!({"project_id": 999}), None, &[]);
    let result = tasks_result(&run);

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
    let result = tasks_result(&run);

    assert_eq!(result["state"], "off", "{result}");
    assert_eq!(
        result["message"],
        "Policies, Targets and Goals are not enabled for this CodeScene account."
    );
}

/// The objectives are read from the configured API with the access token.
pub fn test_reads_the_objectives_api_with_the_token() {
    let run = run_tasks(json!({"project_id": 1}), None, &[]);
    tasks_result(&run);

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
