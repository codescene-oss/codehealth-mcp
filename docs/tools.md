# Tools

The CodeHealth MCP Server tools are organized into five categories:
**Code Health Analysis**, **Code Health Rules Configuration**, **Technical Debt & Project Insights**, **MCP Usage & Impact**, and **Server Management**.

Tools marked **All Users** work with any valid license (standalone or API-connected).
Tools marked **CodeScene Core users (cloud or on-prem)** require authenticated access to a CodeScene instance. They are unavailable with a standalone license.

## Code Health Analysis

These tools analyze source code locally using the embedded CodeScene CLI.

For `code_health_score` and `code_health_review`, `file_path` identifies one literal
file, not a glob pattern. Paths containing brackets, such as Next.js dynamic routes
(`app/[locale]/page.tsx`), are supported without caller-side escaping.

### `code_health_score`

**Availability:** All Users

Calculate the Code Health score for a single source file. By default, returns `Code Health score: <score>`, from 10.0 (optimal) to 1.0 (worst). Use for quick triage, ranking files by maintainability, or checking whether a refactoring improved file-level quality. With the experimental `CS_FLAG_OBJECTIVES=true` flag in API-connected mode, returns JSON with `score` (or null and a `message`), plus `tasks` when open Tasks cover the file.

### `code_health_review`

**Availability:** All Users

Review the Code Health of a single source file and return a detailed review output that includes the score and code smell findings. Use when you need actionable maintainability diagnostics for one file, not just the score. The output includes a Code Health score and code smell details explaining why the score is high or low. For CodeScene Core users, the result also includes `tasks` when Policies or Targets have Tasks not yet fixed in your checkout about the file, in the same shape as `list_code_health_tasks`.

### `pre_commit_code_health_safeguard`

**Availability:** All Users

Review all modified and staged files in a repository and report Code Health degradations before commit. Use as a pre-commit safeguard on local changes to catch regressions and code smells before creating a commit. Returns quality gates summarizing whether the commit passes or fails Code Health thresholds, along with per-file findings. For CodeScene Core users, the result also includes `tasks` when Policies or Targets have Tasks not yet fixed in your checkout about the changed files, in the same shape as `list_code_health_tasks`.

The JSON result also includes a top-level `metadata` object with scope and coverage details from the CLI, such as `status`, `total-modified-file-count`, `code-health-eligible-file-count`, and `checked-file-count`. Use `metadata.status` to distinguish an empty `results` array caused by clean checked changes (`no-issues-found`) from one caused by no applicable staged changes (`no-files-modified`).

### `analyze_change_set`

**Availability:** All Users

Run a branch-level Code Health review for all files that differ between the current HEAD and a base ref. Use as a local PR pre-flight check before opening a pull request, so regressions are caught across the full change set. Returns quality gates (passed/failed) and per-file verdicts (improved, degraded, or stable). For CodeScene Core users, the result also includes `tasks` when Policies or Targets have Tasks not yet fixed in your checkout about the changed files, in the same shape as `list_code_health_tasks`.

The JSON result also includes a top-level `metadata` object with scope and coverage details from the CLI, such as `status`, `total-modified-file-count`, `code-health-eligible-file-count`, and `checked-file-count`. Use `metadata.status` to distinguish an empty `results` array caused by checked files with no degradations (`no-issues-found`) from one caused by no applicable branch changes (`no-files-modified`).

### `code_health_refactoring_business_case`

**Availability:** All Users

Generate a data-driven business case for refactoring a source file. Returns quantified predictions tied to the file's current Code Health, including optimistic and pessimistic outcome estimates for improvements in development speed and defect reduction, with a 90% confidence interval.

The tool supports two target modes:

- **Incremental (default):** omit `target_code_health` to get the next sensible target above the file's current score: 5.15 (industry average), then 9.1 (top 5%), then 10.0 (optimal). This suits step-by-step improvement planning, especially at lower Code Health levels.
- **User-selected:** pass `target_code_health` (1.0–10.0, higher than the current score) to make the business case for any uplift, including a perfect 10.0.

## Code Health Rules Configuration

These tools validate and edit `code-health-rules.json` files, which customize CodeScene's Code Health analysis by adjusting rule weights and thresholds. They are local, filesystem-only operations using the embedded CodeScene CLI and require no access token. When a `config_path` is provided it must be an absolute path; otherwise the CLI uses `.codescene/code-health-rules.json` in the current git repository.

### `rules_config_validate`

**Availability:** All Users

Validate a Code Health rules configuration file. Use after creating or editing a rules file to confirm it is well-formed. Returns a status and a human-readable summary of the number of rule sets, rule overrides, and threshold overrides.

### `rules_config_list_thresholds`

**Availability:** All Users

List the default Code Health thresholds for a programming language (e.g., Python, JavaScript, Java, C#). Use to discover the built-in threshold names and default values before overriding any of them. Returns a JSON object keyed by rule-set name, each with a `thresholds` array of `{ name, value }` entries.

### `rules_config_set_rule`

**Availability:** All Users

Enable or disable a Code Health rule in a rules file. Disabling a rule removes its impact from the Code Health score. Writes to the rules file and returns a confirmation naming the rule, its new state, and the edited rule set. `matching_content_path` is required only when the file defines multiple rule sets.

### `rules_config_set_threshold`

**Availability:** All Users

Set a Code Health threshold value in a rules file (for example, the number of lines at which a function is flagged as a "Large Method"). The value must be a positive integer. Writes to the rules file and returns a confirmation naming the threshold, its new value, and the edited rule set. `matching_content_path` is required only when the file defines multiple rule sets.

## Technical Debt & Project Insights

These tools connect to the CodeScene API to provide project-level analysis data. Sign in with `login` or configure a [Personal Access Token](authentication.md#alternative-personal-access-token-pat).

**Experimental objectives:** Policies, Targets, Tasks and work-session tools are
hidden by default. Set `CS_FLAG_OBJECTIVES=true` (or `1`) in the MCP server's
environment and restart the MCP server to opt in. This also enables the `tasks`
enrichment described above for reviews and delta tools. Without the flag, those
outputs and tool descriptions retain their existing behavior and no objectives
requests are made. Standalone mode never enables these features.

### `select_project`

**Availability:** CodeScene Core users (cloud or on-prem)

List all projects for an organization for selection by the user. Use before other project-scoped tools so the user can pick the project context explicitly. If `default_project_id` is configured, the server returns that project and selection is locked.

### Architecture Verification (experimental)

Set [`CS_FLAG_ARCH_VERIF=true`](configuration-options.md#experimental-architecture-verification-flag) in the MCP server environment to enable these tools. They use the same API as the CodeScene Architecture Verification page. Sign in with OAuth or use a [Personal Access Token](authentication.md#alternative-personal-access-token-pat). The instance must support Architecture Verification for your authentication method and have the feature enabled. Diagram, ADL generation, and evidence calls need an analysis run with the instance flag enabled.

| Tool | What it returns |
|------|-----------------|
| `get_architecture_verification` | A scoped Mermaid diagram and the verification data: elements, dependencies, rules, violations, findings, and suggestions. Set `view: "folder"` to start at the folder structure. By default, the tool uses the repository ADL if present, or the generated architecture otherwise. |
| `generate_architecture_adl` | ADL text in `data.adl`. Pass IDs from `data.suggested-rules` as `include_suggestions` to add those assertions to generated ADL. If the analysis already has repository ADL, returns that text. |
| `get_architecture_edge_evidence` | Source references behind an observed edge. Pass the diagram's `data.scope.id` as `scope`, and the edge's `source-id` and `target-id` as `source` and `target`. |
| `get_architecture_verification_history` | New and resolved violations relative to the project's previous verified analysis. Requires a stored verification summary. |
| `get_architecture_adl_spec` | The ADL versions and constructs supported by the instance. |

Pass a `project_id` to start with the latest analysis. Use the returned `analysis_id` in follow-up calls to keep using that analysis. To drill down, pass a drillable element's `scope-id` (or its `id` if it has no `scope-id`) as `scope`. The MCP client can render the `mermaid` string directly. Generating ADL is read-only; the diagram's `data.suggested-file` is the recommended path if you choose to add it to the repository.

### `list_technical_debt_hotspots_for_project`

**Availability:** CodeScene Core users (cloud or on-prem)

List the technical debt hotspots for a project. Use to identify high-impact technical debt hotspots across a project and prioritize refactoring targets. Returns file paths, Code Health scores, revision counts, and lines of code, with a link to the CodeScene hotspots page.

### `list_technical_debt_hotspots_for_project_file`

**Availability:** CodeScene Core users (cloud or on-prem)

List the technical debt hotspots for a specific file in a project. Use to inspect hotspot metrics for one file before deciding if it should be a refactoring candidate. Returns the Code Health score, revision count, and lines of code for the specified file.

### `list_technical_debt_goals_for_project`

**Availability:** CodeScene Core users (cloud or on-prem)

List the technical debt goals for a project. Use to see all files in a project that currently have explicit technical debt goals in CodeScene. Returns goal data from the latest available analysis, including only files with non-empty goals, along with a link to the Code Biomarkers page.

### `list_technical_debt_goals_for_project_file`

**Availability:** CodeScene Core users (cloud or on-prem)

List the technical debt goals for a specific file in a project. Use when you need goal details for one file before planning targeted refactoring work. Returns data from the latest available analysis.

### `list_code_health_tasks`

**Availability:** Experimental, `CS_FLAG_OBJECTIVES=true`, API-connected only

List the Policies, Targets and Goals that cover a local repository, worded like the Tasks tab of the CodeScene IDE extensions: each Policy and Target is shown with its Goals, which are shown as Tasks. Every Task is evaluated against the files in your checkout, and Tasks already fixed there are left out of the list (they are still counted), so an agent can pick an open Task, improve its files, and call the tool again with `task_id` to confirm the Task is fixed before committing. Returns, per Task, its status in your checkout and at CodeScene, and the files with their current (`now`) and required (`needs`) Code Health, or the Code Health issues of the function to fix. The project is `project_id`, else `default_project_id`, else the one the repository's git remotes identify.

### Work sessions

**Availability:** Experimental, `CS_FLAG_OBJECTIVES=true`, API-connected only

Work sessions show participation in a Task, not an exclusive claim or a completion
signal. They use the CodeScene work-session HTTP API with the active OAuth session
or PAT. The server must support that API and the user must have Area visibility
and `ideapi.read` (list) / `ideapi.write` (start and heartbeat) scopes.

| Tool | Inputs | Behavior |
| --- | --- | --- |
| `list_code_health_work_sessions` | `task_ids`: 1–100 positive Task/Goal IDs | Lists active sessions in `workSessions`. Unknown, archived or invisible Tasks are omitted. Reads do not renew sessions. |
| `start_code_health_work_session` | `task_id` | Starts a session, or returns the user's existing live session without renewing it. Returns `id`, `goalId`, participant details and `expiresAt`. |
| `heartbeat_code_health_work_session` | `task_id`, `session_id` | Renews the owner's live session and returns its updated expiry. |

After selecting a Task with `list_code_health_tasks`, start participation when
beginning work. Heartbeat about every **30 seconds**, only while actively working.
The server expires sessions after **120 seconds** of inactivity. There is no
automatic background heartbeat and no stop/delete endpoint: stop heartbeating
when finished. Expired sessions cannot be revived; start a new one. Starting and
heartbeating can be rejected when the Task or parent is inactive. A Task fixed in
the checkout is not necessarily completed at CodeScene until analysis runs.

Cloud work-session requests go to `https://codescene.io/api`; on-prem requests use
`<CS_ONPREM_URL>/api`. `CS_CLOUD_REBORN_API_URL` may override the Cloud endpoint for
testing; HTTPS is required except for local test servers.

### `code_ownership_for_path`

**Availability:** CodeScene Core users (cloud or on-prem)

Find historical owners of a file or directory and join their contributor status from the same analysis snapshot. Each result retains `owner` and `path` and adds `former_contributor` (`true`, `false`, or `null`), `owner_status`, `reviewer_candidate`, and `ownership_note`.

Recommend a reviewer only when `reviewer_candidate` is `true`, and confirm availability. Former contributors remain visible for knowledge-transfer and handover planning, but are not current reviewer candidates. Missing, conflicting, malformed, or unavailable author status is reported as `unknown` with `reviewer_candidate=false`. No matching files returns `[]`; no owner links are returned.

## MCP Usage & Impact

This tool connects to the CodeScene API to summarize the authenticated user's MCP safeguard activity. It does not require a project to be selected.

### `show_mcp_usage_overview`

**Availability:** CodeScene Core users (cloud or on-prem)

Display an overview of your CodeHealth MCP usage and its impact on Code Health. Use when you want to review safeguard activity, Code Health uplifts, prevented degradations, or the scope and quality of recent MCP-assisted work.

The overview combines lifetime impact metrics with details derived from the latest 250 MCP events: unique files reviewed, average Code Health, perfect-score percentage, quality-gate pass rate, common findings, environments, and most-used tools. Clients that support MCP Apps render an interactive dashboard; other clients receive the same key metrics as Markdown. Per-event user identities are removed from the tool response.

The tool requires authenticated CodeScene API access and is unavailable with a standalone license. On-prem availability depends on the CodeScene version supporting the MCP safeguard insights and outcomes endpoints.

## Server Management

These tools manage authentication, server configuration, installation verification, and skills.

### `login`

**Availability:** All Users

Sign in to CodeScene with OAuth. Opens a browser to complete the flow (waits up to two minutes). Prefer this for interactive desktop use. Not needed when `CS_ACCESS_TOKEN` is already set — a configured PAT blocks OAuth until cleared. Clients that support MCP prompts can start the same flow via the `login` prompt (slash command).

### `logout`

**Availability:** All Users

Sign out of CodeScene OAuth. Calls the CLI logout and clears stored OAuth config (including a signed-out sentinel so the session cannot be silently refreshed). Does not remove `CS_ACCESS_TOKEN`; clear a PAT separately via `set_config` or your MCP client environment. Also available as the `logout` MCP prompt (slash command).

### `get_config`

**Availability:** All Users

Read current CodeHealth MCP Server configuration values. Use to discover available configuration keys, inspect effective values, and understand where each value comes from. Sensitive values (tokens) are masked. This tool cannot be disabled via the `enabled_tools` configuration.

### `set_config`

**Availability:** All Users

Write a CodeHealth MCP Server configuration value. Persists the value to the config file and applies it to the running session immediately. To remove a value, pass an empty string. This tool cannot be disabled via the `enabled_tools` configuration.

### `verify_installation`

**Availability:** All Users

Check if the CodeHealth MCP Server is correctly installed and configured. Use to diagnose setup issues such as missing authentication, unavailable git, absent CodeHealth MCP agent instructions, or environment misconfigurations. Returns PASS/FAIL status for Git Repository, Agent Instructions, Authentication (OAuth via `login` or optional PAT), CLI Connectivity, API Connectivity, and Runtime Environment checks.

### `list_skills`

**Availability:** All Users

List all available skills embedded in this MCP server. Use to discover what skills are available for download or inspection. Returns only skills embedded at compile time.

### `get_skill_manifest`

**Availability:** All Users

Get the file manifest for a specific skill. Use to inspect what files a skill contains, their sizes, and SHA256 hashes before downloading.

### `download_skill`

**Availability:** All Users

Download a single skill to a local directory. Use to install a specific skill into your local skills directory. By default, refuses to overwrite existing skills — set `overwrite=true` to replace an existing skill.

### `sync_skills`

**Availability:** All Users

Download all available skills to a local directory. Use to install every embedded skill at once. By default, skips skills that already exist locally — set `overwrite=true` to replace all existing skills.

### `explain_code_health`

**Availability:** All Users

Explains CodeScene's Code Health metric for assessing code quality and maintainability for both human developers and AI. Returns static documentation text (Markdown) explaining the Code Health model and core concepts. Does not analyze a specific repository or file.

### `explain_code_health_productivity`

**Availability:** All Users

Describes how to build a business case for Code Health improvements. Covers empirical data on how healthy code lets you ship faster with fewer defects. Returns static documentation text with productivity and defect-risk implications. Does not compute project-specific forecasts.

## Prompts

MCP prompts are short chat templates clients can expose as slash commands. They instruct the assistant to call the matching tools.

| Prompt | Description |
|--------|-------------|
| `login` | Sign in to CodeScene with OAuth (calls the `login` tool) |
| `logout` | Sign out of CodeScene OAuth (calls the `logout` tool) |
| `review_code_health` | Review Code Health for the current open file |
| `plan_code_health_refactoring` | Plan a prioritized, low-risk Code Health refactoring |

In VS Code Copilot Chat, invoke them from the slash-command / prompt picker (`mcp.<server>.<prompt>`).

## Summary

| Tool | Availability |
|------|-------------|
| `login` | All Users |
| `logout` | All Users |
| `code_health_score` | All Users |
| `code_health_review` | All Users |
| `pre_commit_code_health_safeguard` | All Users |
| `analyze_change_set` | All Users |
| `code_health_refactoring_business_case` | All Users |
| `rules_config_validate` | All Users |
| `rules_config_list_thresholds` | All Users |
| `rules_config_set_rule` | All Users |
| `rules_config_set_threshold` | All Users |
| `select_project` | CodeScene Core users (cloud or on-prem) |
| Architecture Verification tools | CodeScene Core users with the experimental feature enabled |
| `list_technical_debt_hotspots_for_project` | CodeScene Core users (cloud or on-prem) |
| `list_technical_debt_hotspots_for_project_file` | CodeScene Core users (cloud or on-prem) |
| `list_technical_debt_goals_for_project` | CodeScene Core users (cloud or on-prem) |
| `list_technical_debt_goals_for_project_file` | CodeScene Core users (cloud or on-prem) |
| `list_code_health_tasks` | CodeScene Core users (cloud or on-prem) |
| `code_ownership_for_path` | CodeScene Core users (cloud or on-prem) |
| `show_mcp_usage_overview` | CodeScene Core users (cloud or on-prem) |
| `get_config` | All Users |
| `set_config` | All Users |
| `verify_installation` | All Users |
| `list_skills` | All Users |
| `get_skill_manifest` | All Users |
| `download_skill` | All Users |
| `sync_skills` | All Users |
| `explain_code_health` | All Users |
| `explain_code_health_productivity` | All Users |
