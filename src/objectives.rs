//! Presents the `ObjectivesSnapshot` of `cs objectives` to an agent, worded like the
//! Tasks tab of the CodeScene IDE extensions: Policies and Targets, each with the
//! Goals under it, shown as Tasks, and every result said for "your checkout".

use std::path::Path;

use serde_json::{json, Map, Value};

use crate::cli::CliRunner;
use crate::errors::CliError;

fn kind_label(kind: &str) -> &str {
    match kind {
        "policy" => "Policy",
        "target" => "Target",
        "goal" => "Task",
        other => other,
    }
}

fn metric_label(metric_id: &str) -> &str {
    match metric_id {
        "average-code-health" => "Average Code Health",
        "hotspot-code-health" => "Hotspot Code Health",
        other => other,
    }
}

fn operator_label(operator: &str) -> &str {
    match operator {
        "greater-than" => ">",
        "greater-than-or-equal" => "≥",
        "less-than" => "<",
        "less-than-or-equal" => "≤",
        other => other,
    }
}

/// Why the snapshot has no objectives, as the IDE extensions say it.
pub(crate) fn state_message(state: &str) -> Option<&'static str> {
    match state {
        "signed-out" => Some("Sign in to CodeScene to see the tasks for this project."),
        "no-project" => Some(
            "This repository is not linked to a CodeScene project, so there are no tasks to show. \
             Pass project_id, or set default_project_id with set_config.",
        ),
        "no-area" => Some(
            "This repository is not part of any Area in the linked project, so there are no tasks to show.",
        ),
        "off" => Some("Policies, Targets and Goals are not enabled for this CodeScene account."),
        "unavailable" => Some("CodeScene could not be reached. These results may be outdated."),
        _ => None,
    }
}

fn str_at<'a>(v: &'a Value, path: &[&str]) -> Option<&'a str> {
    path.iter().try_fold(v, |acc, k| acc.get(*k))?.as_str()
}

/// How the local result of an objective reads in the IDE extensions.
pub(crate) fn local_label(local: &Value) -> &'static str {
    let result = local.get("result").and_then(Value::as_str).unwrap_or("");
    let reason = local.get("reason").and_then(Value::as_str).unwrap_or("");
    match (result, reason) {
        ("violated", "finding-present") => "Still present in your checkout",
        ("satisfied", "finding-resolved") => "Fixed in your checkout",
        (_, "subject-removed") => "File removed in your checkout",
        (_, "area-aggregate-unsupported") => "CodeScene only",
        (_, "no-local-files") => "No files of this task are in your checkout",
        (_, "findings-unavailable") | (_, "invalid-definition") => {
            "Could not be checked in your checkout"
        }
        ("violated", _) => "Violated in your checkout",
        ("satisfied", _) => "Satisfied in your checkout",
        _ => "Not checked in your checkout",
    }
}

fn shared_label(shared: Option<&Value>) -> String {
    let Some(shared) = shared else {
        return "Not evaluated by CodeScene yet".to_string();
    };
    let applicability = str_at(shared, &["applicability"]).unwrap_or("");
    let result = str_at(shared, &["result"]);
    match (applicability, result) {
        ("current", Some(r)) => format!("{} at CodeScene", capitalize(r)),
        ("current", None) | ("", _) => "No CodeScene result yet".to_string(),
        (a, Some(r)) => format!("CodeScene result is {} (was {r})", applicability_text(a)),
        (a, None) => format!("CodeScene result is {}", applicability_text(a)),
    }
}

fn applicability_text(applicability: &str) -> String {
    match applicability {
        "stale" => "outdated".to_string(),
        other => other.replace('-', " "),
    }
}

fn capitalize(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        Some(c) => c.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

fn threshold_text(threshold: &Value) -> String {
    let op = operator_label(str_at(threshold, &["operator"]).unwrap_or(""));
    let value = threshold.get("value").cloned().unwrap_or(Value::Null);
    if str_at(threshold, &["mode"]) == Some("relative") {
        format!("{op} baseline +{value}%")
    } else {
        format!("{op} {value}")
    }
}

/// The title of an objective: the Code Health issues of a recommendation Goal, else
/// its metric and threshold.
pub(crate) fn title(objective: &Value) -> String {
    let issues: Vec<&str> = objective
        .pointer("/subject/recommendation/evidence/code-health-issues")
        .and_then(Value::as_array)
        .map(|a| a.iter().filter_map(Value::as_str).collect())
        .unwrap_or_default();
    if !issues.is_empty() {
        return issues.join(", ");
    }
    let metric = metric_label(str_at(objective, &["metric-id"]).unwrap_or(""));
    let threshold = objective
        .get("threshold")
        .map(threshold_text)
        .unwrap_or_default();
    format!("{metric} {threshold}").trim().to_string()
}

fn insert_some(m: &mut Map<String, Value>, key: &str, value: Option<Value>) {
    if let Some(v) = value.filter(|v| !v.is_null()) {
        m.insert(key.to_string(), v);
    }
}

fn file_entry(file: &Value) -> Value {
    let mut m = Map::new();
    insert_some(&mut m, "path", file.get("path").cloned());
    insert_some(&mut m, "line", file.get("line").cloned());
    insert_some(&mut m, "status", file.get("result").cloned());
    insert_some(&mut m, "reason", file.get("reason").cloned());
    insert_some(&mut m, "now", file.get("value").cloned());
    insert_some(&mut m, "needs", file.get("comparison-value").cloned());
    Value::Object(m)
}

fn recommendation_entry(objective: &Value) -> Option<Value> {
    let rec = objective.pointer("/subject/recommendation")?;
    let mut m = Map::new();
    insert_some(&mut m, "scope", rec.get("scope").cloned());
    insert_some(&mut m, "function", rec.get("target").cloned());
    insert_some(&mut m, "type", rec.get("recommendation-type").cloned());
    insert_some(&mut m, "text", rec.get("text").cloned());
    insert_some(
        &mut m,
        "code_health_issues",
        rec.pointer("/evidence/code-health-issues").cloned(),
    );
    Some(Value::Object(m))
}

fn objective_entry(objective: &Value) -> Value {
    let kind = str_at(objective, &["kind"]).unwrap_or("");
    let local = objective.get("local").cloned().unwrap_or(Value::Null);
    let mut m = Map::new();
    m.insert("kind".into(), json!(kind_label(kind)));
    insert_some(&mut m, "id", objective.get("id").cloned());
    m.insert("title".into(), json!(title(objective)));
    insert_some(&mut m, "status", local.get("result").cloned());
    m.insert("in_your_checkout".into(), json!(local_label(&local)));
    m.insert(
        "at_codescene".into(),
        json!(shared_label(objective.get("shared"))),
    );
    insert_some(
        &mut m,
        "created_by",
        objective.get("created-by-display-name").cloned(),
    );
    insert_some(&mut m, "recommendation", recommendation_entry(objective));
    if let Some(files) = local.get("files").and_then(Value::as_array) {
        m.insert(
            "files".into(),
            Value::Array(files.iter().map(file_entry).collect()),
        );
    }
    Value::Object(m)
}

fn parent_key(objective: &Value) -> Option<(String, i64)> {
    let parent = objective.get("parent")?;
    Some((
        str_at(parent, &["kind"])?.to_string(),
        parent.get("id")?.as_i64()?,
    ))
}

fn objective_key(objective: &Value) -> Option<(String, i64)> {
    Some((
        str_at(objective, &["kind"])?.to_string(),
        objective.get("id")?.as_i64()?,
    ))
}

fn local_result(objective: &Value) -> &str {
    str_at(objective, &["local", "result"]).unwrap_or("")
}

fn summary(tasks: &[&Value]) -> Value {
    let count = |r: &str| tasks.iter().filter(|t| local_result(t) == r).count();
    json!({
        "tasks": tasks.len(),
        "open": count("violated"),
        "fixed": count("satisfied"),
        "not_checked": count("indeterminate"),
    })
}

fn group(
    parent: Option<&Value>,
    key: Option<&(String, i64)>,
    tasks: &[&Value],
    all: &[&Value],
) -> Value {
    let mut m = Map::new();
    match (parent, key) {
        (Some(p), _) => {
            m.insert("parent".into(), objective_entry(p));
        }
        (None, Some((kind, id))) => {
            m.insert(
                "parent".into(),
                json!({"kind": kind_label(kind), "id": id,
                       "title": "Details not available in this repository"}),
            );
        }
        (None, None) => {
            m.insert(
                "parent".into(),
                json!({"title": "Other tasks", "note": "Not part of a Target or Policy"}),
            );
        }
    }
    m.insert("progress".into(), summary(all));
    m.insert(
        "tasks".into(),
        Value::Array(tasks.iter().map(|t| objective_entry(t)).collect()),
    );
    Value::Object(m)
}

fn is_goal(objective: &Value) -> bool {
    str_at(objective, &["kind"]) == Some("goal")
}

/// Whether `task` is listed: the one asked for by `task_id`, whatever its result, else
/// every Task not fixed in the checkout. A fixed Task is done for the agent, so it is
/// left out, though still counted in the summary and the progress of its parent.
fn shown(task: &Value, task_id: Option<i64>) -> bool {
    match task_id {
        Some(id) => task.get("id").and_then(Value::as_i64) == Some(id),
        None => local_result(task) != "satisfied",
    }
}

fn shown_tasks<'a>(all: &[&'a Value], task_id: Option<i64>) -> Vec<&'a Value> {
    all.iter().copied().filter(|t| shown(t, task_id)).collect()
}

/// Groups the objectives as the Tasks tab does: each Policy, then each Target, with
/// its shown Tasks, then Tasks whose parent is not in the snapshot, then those without
/// one. A parent whose Tasks are all fixed is left out with them; one without Tasks in
/// this repository is listed when no `task_id` is asked for.
fn groups(objectives: &[Value], task_id: Option<i64>) -> Vec<Value> {
    let tasks: Vec<&Value> = objectives.iter().filter(|o| is_goal(o)).collect();
    let parents: Vec<&Value> = objectives.iter().filter(|o| !is_goal(o)).collect();
    let tasks_of = |key: Option<&(String, i64)>| -> Vec<&Value> {
        tasks
            .iter()
            .copied()
            .filter(|t| parent_key(t).as_ref() == key)
            .collect()
    };
    let mut out = Vec::new();
    let mut push = |parent: Option<&Value>, key: Option<&(String, i64)>| {
        let all = tasks_of(key);
        let own = shown_tasks(&all, task_id);
        let listed = if task_id.is_some() || key.is_none() {
            !own.is_empty()
        } else {
            !own.is_empty() || (parent.is_some() && all.is_empty())
        };
        if listed {
            out.push(group(parent, key, &own, &all));
        }
    };
    for kind in ["policy", "target"] {
        for p in parents
            .iter()
            .filter(|p| str_at(p, &["kind"]) == Some(kind))
        {
            push(Some(p), objective_key(p).as_ref());
        }
    }
    let known: Vec<Option<(String, i64)>> = parents.iter().map(|p| objective_key(p)).collect();
    let mut missing: Vec<(String, i64)> = tasks
        .iter()
        .filter_map(|t| parent_key(t))
        .filter(|k| !known.contains(&Some(k.clone())))
        .collect();
    missing.dedup();
    for key in &missing {
        push(None, Some(key));
    }
    push(None, None);
    out
}

const NEXT_STEPS: &str = "To fix an open Task, improve the files listed under it until the \
    Task is satisfied: for a Code Health threshold, raise each file's score from `now` to \
    `needs`; for a recommendation, resolve the listed Code Health issues in that function. \
    Use code_health_review to see what to change, then call this tool again with task_id \
    to confirm the Task is fixed in your checkout. Results marked \"CodeScene only\" cover \
    a whole Area and can only be evaluated by CodeScene after the change is analyzed.";

const ALL_FIXED: &str = "All tasks are fixed in your checkout. CodeScene evaluates them again \
    once the change is analyzed.";

/// Why no Task is listed, when that is not said by the state: `task_id` names none, the
/// project has none, or all `tasks` are fixed in the checkout. None otherwise.
fn outcome_message(
    state: &str,
    task_id: Option<i64>,
    tasks: &[&Value],
    no_objectives: bool,
) -> Option<String> {
    if let Some(id) = task_id.filter(|_| tasks.is_empty()) {
        return Some(format!("No Task with id {id} covers this repository."));
    }
    if state == "ok" && no_objectives {
        return Some("No tasks for this project.".to_string());
    }
    let all_fixed = !tasks.is_empty() && tasks.iter().all(|t| local_result(t) == "satisfied");
    (task_id.is_none() && all_fixed).then(|| ALL_FIXED.to_string())
}

/// The agent-facing view of `snapshot`, only Task `task_id` when given.
pub(crate) fn present(snapshot: &Value, task_id: Option<i64>) -> Value {
    let state = str_at(snapshot, &["state"]).unwrap_or("unavailable");
    let objectives: &[Value] = snapshot
        .get("objectives")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    let groups = groups(objectives, task_id);
    let tasks: Vec<&Value> = objectives
        .iter()
        .filter(|o| is_goal(o))
        .filter(|o| task_id.is_none() || o.get("id").and_then(Value::as_i64) == task_id)
        .collect();
    let open = tasks.iter().any(|t| local_result(t) != "satisfied");
    let mut m = Map::new();
    m.insert("state".into(), json!(state));
    insert_some(&mut m, "message", state_message(state).map(|s| json!(s)));
    insert_some(&mut m, "project", snapshot.get("project").cloned());
    insert_some(
        &mut m,
        "refreshed_at",
        snapshot.get("refreshed-at").cloned(),
    );
    m.insert("summary".into(), summary(&tasks));
    insert_some(
        &mut m,
        "message",
        outcome_message(state, task_id, &tasks, objectives.is_empty()).map(Value::from),
    );
    m.insert("groups".into(), Value::Array(groups));
    if open {
        m.insert("next_steps".into(), json!(NEXT_STEPS));
    }
    Value::Object(m)
}

/// The project for `cs objectives`: `project_id`, else the configured default.
pub(crate) fn project_id(project_id: Option<i64>) -> Option<String> {
    project_id.map(|id| id.to_string()).or_else(|| {
        std::env::var("CS_DEFAULT_PROJECT_ID")
            .ok()
            .filter(|v| !v.trim().is_empty())
    })
}

/// The arguments of `cs objectives` for `project_id`, only about `paths` when given.
/// Each path is passed as one `--path=` argument, so none can be read as an option.
pub(crate) fn objectives_args(project_id: Option<&str>, paths: &[String]) -> Vec<String> {
    let mut args = vec![
        "objectives".to_string(),
        "--output-format".to_string(),
        "json".to_string(),
    ];
    if let Some(id) = project_id {
        args.extend(["--project-id".to_string(), id.to_string()]);
    }
    args.extend(paths.iter().map(|p| format!("--path={p}")));
    args
}

/// Runs `cs objectives` in `repo_root` and parses its `ObjectivesSnapshot`.
pub(crate) async fn read_snapshot(
    runner: &dyn CliRunner,
    repo_root: &Path,
    args: &[String],
) -> Result<Value, CliError> {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let output = runner.run(&args, Some(repo_root)).await?;
    serde_json::from_str(&output).map_err(|e| CliError::InvalidOutput(e.to_string()))
}

/// The Tasks covering `paths`, relative to `repo_root`, presented as by
/// `list_code_health_tasks`. None when none is left to fix or they cannot be read: callers
/// add them to their result as context, which must not fail because of them.
pub(crate) async fn tasks_for_files(
    runner: &dyn CliRunner,
    repo_root: &Path,
    paths: &[String],
) -> Option<Value> {
    if paths.is_empty() {
        return None;
    }
    let args = objectives_args(project_id(None).as_deref(), paths);
    let snapshot = read_snapshot(runner, repo_root, &args).await.ok()?;
    let presented = present(&snapshot, None);
    let listed = presented["groups"].as_array().is_some_and(|gs| {
        gs.iter()
            .any(|g| g["tasks"].as_array().is_some_and(|t| !t.is_empty()))
    });
    (presented["state"] == "ok" && listed).then_some(presented)
}

/// The repository root of `file` and its path relative to it, with `/` separators.
fn repo_relative(file: &Path) -> Option<(std::path::PathBuf, String)> {
    let file = std::fs::canonicalize(file).ok()?;
    let root = std::fs::canonicalize(crate::cli::find_git_root(&file)?).ok()?;
    let rel = file
        .strip_prefix(&root)
        .ok()?
        .to_string_lossy()
        .replace('\\', "/");
    Some((root, rel))
}

/// The Tasks left to fix about `file`, see `tasks_for_files`. None in standalone mode,
/// where there are no Tasks, and for a file outside a git repository.
pub(crate) async fn tasks_for_file(server: &crate::CodeSceneServer, file: &Path) -> Option<Value> {
    if !server.objectives_enabled || server.is_standalone {
        return None;
    }
    let (root, rel) = repo_relative(file)?;
    tasks_for_files(&*server.cli_runner, &root, &[rel]).await
}

/// The JSON of `delta` with the Tasks covering the changed files, unless `server` is
/// standalone, where there are no Tasks. `repo` is any path in the repository; the changed files are
/// those `delta` names and those that differ from `revision`, as the delta only names
/// files whose Code Health changed.
pub(crate) async fn delta_with_tasks(
    server: &crate::CodeSceneServer,
    repo: &Path,
    revision: &str,
    delta: &crate::delta::DeltaResult,
) -> String {
    let unchanged = serde_json::to_string(delta).unwrap_or_default();
    let root = crate::cli::find_git_root(repo);
    let Some(root) = root.filter(|_| server.objectives_enabled && !server.is_standalone) else {
        return unchanged;
    };
    let mut paths: Vec<String> = delta.results.iter().map(|r| r.name.clone()).collect();
    paths.extend(crate::git_repository::changed_files(&root, revision).await);
    paths.sort();
    paths.dedup();
    match tasks_for_files(&*server.cli_runner, &root, &paths).await {
        Some(tasks) => {
            let mut result = serde_json::to_value(delta).unwrap_or(Value::Null);
            if let Some(map) = result.as_object_mut() {
                map.insert("tasks".into(), tasks);
            }
            result.to_string()
        }
        None => unchanged,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::tests::MockCliRunner;

    fn calls_of(cli: &MockCliRunner) -> std::sync::Arc<std::sync::Mutex<Vec<Vec<String>>>> {
        cli.calls()
    }

    #[tokio::test]
    async fn tasks_for_files_reads_only_the_given_paths() {
        let cli = MockCliRunner::with_ok(&snapshot().to_string());
        let calls = calls_of(&cli);
        let tasks = tasks_for_files(&cli, Path::new("/repo"), &["src/orders.js".into()])
            .await
            .expect("tasks");
        assert_eq!(tasks["summary"]["tasks"], json!(2));
        let args = calls.lock().unwrap()[0].clone();
        assert_eq!(&args[..3], ["objectives", "--output-format", "json"]);
        assert_eq!(
            args.last().map(String::as_str),
            Some("--path=src/orders.js")
        );
    }

    #[tokio::test]
    async fn tasks_for_files_is_none_without_tasks_or_on_failure() {
        let no_area = MockCliRunner::with_ok(r#"{"state":"no-area","objectives":[]}"#);
        assert!(
            tasks_for_files(&no_area, Path::new("/repo"), &["a.js".into()])
                .await
                .is_none()
        );
        let failing = MockCliRunner::with_err(1, "Invalid arguments");
        assert!(
            tasks_for_files(&failing, Path::new("/repo"), &["a.js".into()])
                .await
                .is_none()
        );
        let untouched = MockCliRunner::with_ok("{}");
        let calls = calls_of(&untouched);
        assert!(tasks_for_files(&untouched, Path::new("/repo"), &[])
            .await
            .is_none());
        assert!(calls.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn delta_with_tasks_reads_none_in_standalone_mode() {
        let cli = MockCliRunner::with_ok(&snapshot().to_string());
        let calls = calls_of(&cli);
        let delta = crate::delta::analyze_delta_output(
            r#"{"results":[{"name":"src/a.js","old-score":9.0,"new-score":8.0,"findings":[]}]}"#,
        );
        let mut server = crate::tests::make_cli_mock_server(cli);
        server.is_standalone = true;
        let out = delta_with_tasks(&server, Path::new("."), "HEAD", &delta).await;
        assert!(!out.contains("\"tasks\""), "{out}");
        assert!(calls.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn disabled_delta_is_unchanged_without_objectives_calls() {
        let _guard = crate::config::lock_test_env();
        let cli = MockCliRunner::with_ok(&snapshot().to_string());
        let calls = cli.calls();
        let server = crate::tests::make_cli_mock_server(cli);
        let delta = crate::delta::analyze_delta_output(r#"{"results":[]}"#);
        let directory = tempfile::tempdir().unwrap();
        std::fs::create_dir(directory.path().join(".git")).unwrap();
        let result = delta_with_tasks(&server, directory.path(), "HEAD", &delta).await;
        assert_eq!(result, serde_json::to_string(&delta).unwrap());
        assert!(calls.lock().unwrap().is_empty());
    }

    #[test]
    fn objectives_args_pass_each_path_as_one_argument() {
        assert_eq!(
            objectives_args(Some("7"), &["-weird.js".into()]),
            [
                "objectives",
                "--output-format",
                "json",
                "--project-id",
                "7",
                "--path=-weird.js"
            ]
        );
    }

    fn snapshot() -> Value {
        json!({
            "repo-root": "/repo", "state": "ok", "project": {"id": "11", "name": "acme"},
            "objectives": [
                {"kind": "target", "id": 1, "metric-id": "hotspot-code-health",
                 "threshold": {"operator": "greater-than-or-equal", "mode": "absolute", "value": 8.0},
                 "created-by-display-name": "Ada",
                 "shared": {"applicability": "current", "result": "violated", "value": 7.2},
                 "local": {"result": "indeterminate", "reason": "area-aggregate-unsupported"}},
                {"kind": "goal", "id": 2, "metric-id": "average-code-health",
                 "parent": {"kind": "target", "id": 1},
                 "threshold": {"operator": "greater-than-or-equal", "mode": "absolute", "value": 8.0},
                 "local": {"result": "violated", "reason": "threshold-not-met",
                           "files": [{"path": "src/orders.js", "result": "violated",
                                      "reason": "threshold-not-met", "value": 6.0,
                                      "comparison-value": 8.0}]}},
                {"kind": "goal", "id": 3, "metric-id": "average-code-health",
                 "threshold": {"operator": "greater-than", "mode": "relative", "value": 5},
                 "subject": {"type": "recommendation",
                             "recommendation": {"scope": "function", "target": "processOrder",
                                                "text": "Split it",
                                                "evidence": {"code-health-issues": ["Complex Method"]}}},
                 "local": {"result": "satisfied", "reason": "finding-resolved",
                           "files": [{"path": "src/a.js", "result": "satisfied",
                                      "reason": "finding-resolved"}]}}
            ]
        })
    }

    #[test]
    fn groups_tasks_under_their_target_then_the_other_tasks() {
        let out = present(&snapshot(), None);
        assert_eq!(
            out["summary"],
            json!({"tasks": 2, "open": 1, "fixed": 1, "not_checked": 0})
        );
        assert_eq!(
            out["groups"][0],
            json!({
                "parent": {"kind": "Target", "id": 1, "title": "Hotspot Code Health ≥ 8.0",
                           "in_your_checkout": "CodeScene only",
                           "at_codescene": "Violated at CodeScene", "created_by": "Ada",
                           "status": "indeterminate"},
                "progress": {"tasks": 1, "open": 1, "fixed": 0, "not_checked": 0},
                "tasks": [{"kind": "Task", "id": 2, "title": "Average Code Health ≥ 8.0",
                           "status": "violated", "in_your_checkout": "Violated in your checkout",
                           "at_codescene": "Not evaluated by CodeScene yet",
                           "files": [{"path": "src/orders.js", "status": "violated",
                                      "reason": "threshold-not-met", "now": 6.0, "needs": 8.0}]}]
            })
        );
        assert_eq!(
            out["groups"].as_array().map(Vec::len),
            Some(1),
            "Task 3 is fixed in the checkout, so Other tasks is left out: {out}"
        );
        assert!(out.get("next_steps").is_some());
    }

    #[test]
    fn task_id_shows_a_fixed_task_to_confirm_it() {
        let out = present(&snapshot(), Some(3));
        let groups = out["groups"].as_array().unwrap();
        assert_eq!(
            groups[0]["parent"],
            json!({"title": "Other tasks", "note": "Not part of a Target or Policy"})
        );
        let task = &groups[0]["tasks"][0];
        assert_eq!(task["in_your_checkout"], json!("Fixed in your checkout"));
        assert_eq!(
            task["recommendation"],
            json!({"scope": "function", "function": "processOrder", "text": "Split it",
                   "code_health_issues": ["Complex Method"]})
        );
        assert!(out.get("next_steps").is_none());
    }

    fn fixed(mut snapshot: Value) -> Value {
        for o in snapshot["objectives"].as_array_mut().unwrap() {
            if o["kind"] == "goal" {
                o["local"] = json!({"result": "satisfied", "reason": "threshold-met"});
            }
        }
        snapshot
    }

    #[test]
    fn fixed_tasks_and_their_parents_are_left_out() {
        let out = present(&fixed(snapshot()), None);
        assert_eq!(out["groups"], json!([]));
        assert_eq!(
            out["summary"],
            json!({"tasks": 2, "open": 0, "fixed": 2, "not_checked": 0})
        );
        assert_eq!(
            out["message"],
            json!("All tasks are fixed in your checkout. CodeScene evaluates them again once the change is analyzed.")
        );
        assert!(out.get("next_steps").is_none());
    }

    #[test]
    fn a_parent_without_tasks_here_is_still_listed() {
        let mut snap = snapshot();
        snap["objectives"]
            .as_array_mut()
            .unwrap()
            .retain(|o| o["kind"] != "goal");
        let out = present(&snap, None);
        assert_eq!(out["groups"][0]["parent"]["kind"], json!("Target"));
        assert_eq!(out["groups"][0]["tasks"], json!([]));
    }

    #[tokio::test]
    async fn tasks_for_files_is_none_when_all_are_fixed() {
        let cli = MockCliRunner::with_ok(&fixed(snapshot()).to_string());
        assert!(tasks_for_files(&cli, Path::new("/repo"), &["a.js".into()])
            .await
            .is_none());
    }

    #[test]
    fn task_id_keeps_only_that_task_and_its_parent() {
        let out = present(&snapshot(), Some(2));
        let groups = out["groups"].as_array().unwrap();
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0]["parent"]["kind"], json!("Target"));
        assert_eq!(groups[0]["tasks"][0]["id"], json!(2));
    }

    #[test]
    fn unknown_task_id_says_so() {
        let out = present(&snapshot(), Some(99));
        assert_eq!(
            out["message"],
            json!("No Task with id 99 covers this repository.")
        );
        assert_eq!(out["groups"], json!([]));
    }

    #[test]
    fn a_state_without_objectives_explains_why() {
        let out = present(&json!({"state": "no-area", "objectives": []}), None);
        assert_eq!(
            out["message"],
            json!("This repository is not part of any Area in the linked project, so there are no tasks to show.")
        );
        assert!(out.get("next_steps").is_none());
    }

    #[test]
    fn a_parent_that_is_not_in_the_snapshot_is_named() {
        let out = present(
            &json!({"state": "ok", "objectives": [
                {"kind": "goal", "id": 5, "parent": {"kind": "policy", "id": 9},
                 "local": {"result": "violated", "reason": "threshold-not-met"}}]}),
            None,
        );
        assert_eq!(
            out["groups"][0]["parent"],
            json!({"kind": "Policy", "id": 9, "title": "Details not available in this repository"})
        );
    }

    #[test]
    fn shared_results_read_like_the_extension() {
        assert_eq!(shared_label(None), "Not evaluated by CodeScene yet");
        assert_eq!(
            shared_label(Some(
                &json!({"applicability": "stale", "result": "satisfied"})
            )),
            "CodeScene result is outdated (was satisfied)"
        );
        assert_eq!(
            shared_label(Some(&json!({"applicability": "pending"}))),
            "CodeScene result is pending"
        );
    }
}
