# Configuration Options

The CodeHealth MCP Server can be configured in three ways, listed from easiest to most involved:

### 1. Ask your AI assistant (easiest)

The simplest way to configure the MCP server is to ask your AI assistant directly. The MCP server has built-in `set_config` and `get_config` tools that the AI assistant can call on your behalf. Just tell it what you want in plain language:

> "Set my CodeScene access token to cs_abc123def456"

> "Connect to our on-prem CodeScene at [https://codescene.mycompany.com](https://codescene.mycompany.com)"

> "Set my default CodeScene project to 42"

> "Disable the CodeScene version update check"

> "Disable CodeScene agent instructions setup hints"

The AI will use the `set_config` tool to save the value persistently. You can verify any setting by asking:

> "What is my current CodeScene configuration?"



### 2. Environment variables in your MCP client config

Set environment variables in your editor's MCP configuration file. This is the standard approach when you want settings checked into a project or shared across a team. Examples are shown for each option below.

### 3. Config file (managed automatically)

The `set_config` tool (option 1 above) persists values to a JSON config file at:

- **macOS:** `~/Library/Application Support/codehealth-mcp/config.json`
- **Linux:** `~/.config/codehealth-mcp/config.json`
- **Windows:** `%LOCALAPPDATA%/codehealth-mcp/config.json`

Environment variables set by your MCP client always take precedence over values stored in the config file.

---



## Experimental objectives flag (environment only)

Set `CS_FLAG_OBJECTIVES=true` or `CS_FLAG_OBJECTIVES=1` in the MCP server's
environment to enable Policies, Targets, Tasks and work sessions. It is **off by
default**; all other values leave it disabled. Restart the MCP server after
changing the flag. This is not a persisted `set_config` option.

When off, the new tools are absent from discovery and cannot be called, server
instructions and tool descriptions omit them, and reviews/deltas make no
objectives requests. `code_health_score` keeps its legacy text response. When on
in API-connected mode, it returns JSON and the analysis tools may include open
`tasks`. Standalone mode never enables objectives, and `enabled_tools` cannot
bypass the flag. See [Tools](tools.md#work-sessions) for participation semantics.

```json
"env": {
  "CS_FLAG_OBJECTIVES": "true"
}
```

## Experimental Architecture Verification flag

Set `CS_FLAG_ARCH_VERIF=true` or `CS_FLAG_ARCH_VERIF=1` in the MCP server's environment, then restart the server to enable the [Architecture Verification tools](tools.md#architecture-verification-experimental). They are hidden by default. `CS_ENABLED_TOOLS` can further restrict them, and standalone licenses cannot use them. Unlike the CodeScene instance's separate `architecture-verification` flag, this flag controls only MCP tool registration. It is an environment variable and cannot be set with `set_config`.

## `debug`

|                          |                                  |
| ------------------------ | -------------------------------- |
| **Environment variable** | `CS_DEBUG`                       |
| **Default**              | `false`                          |

Set to `"true"` or `"1"` to log project matching and telemetry diagnostics to
stderr and, when file logging is enabled, the server's log files. You can also enable it at runtime
with `set_config` using key `debug` and value `true`; no restart is required.

Logs include canonical repository IDs, matched project IDs (including empty
results), and failure reasons. Explicit project IDs and matching timeouts are
also logged. Each attempted repository ID is logged with its own matched project
IDs and result (`matched`, `no-project-ids`, or `repository-not-found`). Missing
mappings include a troubleshooting hint about SSH host aliases, repository paths,
and account access. SSH aliases are not resolved automatically, so this hint
identifies a possible cause, not a confirmed diagnosis.

Telemetry logs report whether tracking is enabled (`enabled=true`) or disabled
(`enabled=false`) for each attempted event, even when tracking is turned off.
They also record each outgoing POST's event type and its response HTTP
status and success flag, or a `transport-error` failure reason. These messages
do not include request or response bodies, headers, raw endpoint URLs, or raw
transport error details.

Credentials and raw Git remote URLs are never included in these
diagnostic messages. Repository and project identifiers may still be private;
review logs before sharing them.

Matching diagnostics run as part of usage analytics attribution. If
`disable_tracking` is enabled, that attribution does not run and no project
matching diagnostics are emitted. Disable debug logging again with value `false`.

## `access_token`


|                          |                                                             |
| ------------------------ | ----------------------------------------------------------- |
| **Environment variable** | `CS_ACCESS_TOKEN`                                           |
| **Sensitive**            | Yes (value is masked in tool output)                        |
| **Required**             | No for interactive OAuth; yes for CI/headless without OAuth |


Optional static credential for the CodeHealth MCP Server. Prefer the `login` tool for interactive use. This can be:

- **Personal Access Token (PAT)** — obtained from your CodeScene instance. Suitable for CI/CD and headless environments.
- **Standalone access token** — if you purchased MCP separately.

When `CS_ACCESS_TOKEN` is set it always takes precedence over a stored OAuth session and **blocks** the `login` tool until cleared.

The type of credential determines which tools are available:

- **OAuth / Personal Access Token** — Enables the full tool set, including project-level features such as technical debt hotspots, goals, and code ownership lookups.
- **Standalone access token** — Enables local Code Health analysis tools only (scoring, review, refactoring). Project-level and API-dependent features are not available.

Changing this value may require a **server restart** for tool registration changes to take effect.

See [Authentication](authentication.md) for the recommended login flow and instructions on creating a PAT.

## `account_id`


|                          |                                              |
| ------------------------ | -------------------------------------------- |
| **Environment variable** | `CS_ACCOUNT_ID`                              |
| **Sensitive**            | No                                           |
| **API-only**             | Yes (hidden when using a standalone license) |
| **Required**             | No                                           |


Optional CodeScene Cloud account/tenant ID for OAuth. Use this only if you belong to **multiple** Cloud accounts and need to pin login to a specific one.

> **Note:** Prefer the `switch_account` tool (or **CodeHealth MCP: Switch Account**) to pick an account by name. You do not need to look up the numeric ID unless you are pinning `account_id` before a first login.

- Must be a **positive integer**.
- To change accounts while signed in, use the `switch_account` tool (or **CodeHealth MCP: Switch Account**), not `set_config` alone.
- For a first login you may set this **before** calling `login`; keep it set afterward so token refresh uses the matching credential slot.
- Unset → the browser session’s current Cloud account is used (browser-selected credential slot).
- Does **not** affect PAT / `CS_ACCESS_TOKEN` auth or on-prem OAuth.

**Example — switch while signed in:**

> "Switch my CodeScene account to CodeScene OSS"

**Example — pin before first login:**

> "Set my CodeScene account ID to 123"

**Example — environment variable:**

```json
{
  "servers": {
    "codescene": {
      "type": "stdio",
      "command": "npx",
      "args": ["@codescene/codehealth-mcp"],
      "env": {
        "CS_ACCOUNT_ID": "123"
      }
    }
  }
}
```

See [Authentication](authentication.md) for the multi-account OAuth flow.

## `onprem_url`


|                          |                                              |
| ------------------------ | -------------------------------------------- |
| **Environment variable** | `CS_ONPREM_URL`                              |
| **Sensitive**            | No                                           |
| **API-only**             | Yes (hidden when using a standalone license) |


The base URL of your self-hosted CodeScene instance. Only required when connecting to a CodeScene on-prem installation rather than CodeScene Cloud.

Provide the root URL without a trailing slash, for example:

```
https://codescene.mycompany.com
```

When this option is not set, the MCP server connects to CodeScene Cloud by default.

When usage tracking is enabled for an on-prem connection, telemetry events include
`git-author-email`, resolved from Git's current author identity in the tool's
repository (or the current workspace for tools without a file path). Git author
environment overrides and Git configuration are respected. If the identity
cannot be resolved, the field is omitted and a diagnostic warning is logged
without the identity. Cloud telemetry never includes this field.

**Example — npx:**

```json
{
  "servers": {
    "codescene": {
      "type": "stdio",
      "command": "npx",
      "args": ["@codescene/codehealth-mcp"],
      "env": {
        "CS_ACCESS_TOKEN": "your-token-here",
        "CS_ONPREM_URL": "https://codescene.mycompany.com"
      }
    }
  }
}
```

**Example — Static binary (Homebrew / Windows):**

```json
{
  "servers": {
    "codescene": {
      "type": "stdio",
      "command": "cs-mcp",
      "env": {
        "CS_ACCESS_TOKEN": "your-token-here",
        "CS_ONPREM_URL": "https://codescene.mycompany.com"
      }
    }
  }
}
```

**Example — Docker:**

```json
{
  "servers": {
    "codescene": {
      "type": "stdio",
      "command": "docker",
      "args": [
        "run", "-i", "--rm",
        "-e", "CS_ACCESS_TOKEN",
        "-e", "CS_ONPREM_URL",
        "-e", "CS_MOUNT_PATH=/path/to/your/code",
        "--mount", "type=bind,src=/path/to/your/code,dst=/mount/,ro",
        "codescene/codescene-mcp"
      ],
      "env": {
        "CS_ACCESS_TOKEN": "your-token-here",
        "CS_ONPREM_URL": "https://codescene.mycompany.com"
      }
    }
  }
}
```



## `default_project_id`


|                          |                                              |
| ------------------------ | -------------------------------------------- |
| **Environment variable** | `CS_DEFAULT_PROJECT_ID`                      |
| **Sensitive**            | No                                           |
| **API-only**             | Yes (hidden when using a standalone license) |


Pre-selects a CodeScene project by its numeric ID, skipping the interactive project selection step. This is useful when you always work within a single project and want to avoid being prompted each time. This option is for CodeScene users only; standalone MCP users do not have projects.

You can find your project ID by using the `select_project` tool, which lists all available projects with their IDs.

## `disable_version_check`


|                          |                                     |
| ------------------------ | ----------------------------------- |
| **Environment variable** | `CS_DISABLE_VERSION_CHECK`          |
| **Sensitive**            | No                                  |
| **Hidden**               | Yes (not shown in default listings) |


Set to `"true"` to suppress the automatic version-check network request that the server makes on startup. By default, the server checks for newer versions and includes an update notice in tool responses when one is available.

You may want to disable this in air-gapped environments or if the extra network call is undesirable.

**Example — npx:**

```json
{
  "servers": {
    "codescene": {
      "type": "stdio",
      "command": "npx",
      "args": ["@codescene/codehealth-mcp"],
      "env": {
        "CS_ACCESS_TOKEN": "your-token-here",
        "CS_DISABLE_VERSION_CHECK": "1"
      }
    }
  }
}
```

**Example — Static binary (Homebrew / Windows):**

```json
{
  "servers": {
    "codescene": {
      "type": "stdio",
      "command": "cs-mcp",
      "env": {
        "CS_ACCESS_TOKEN": "your-token-here",
        "CS_DISABLE_VERSION_CHECK": "1"
      }
    }
  }
}
```



## `disable_setup_hint`


|                          |                                     |
| ------------------------ | ----------------------------------- |
| **Environment variable** | `CS_DISABLE_SETUP_HINT`             |
| **Sensitive**            | No                                  |
| **Hidden**               | Yes (not shown in default listings) |


Set to `"true"` to suppress setup hints on eligible tool responses that offer to add CodeScene guidance to a repository-local agent instructions file. The server never creates or edits an instructions file without explicit user consent.

You can also disable the hints with the `set_config` tool by setting `disable_setup_hint` to `true`.

## HTTP proxy configuration

Set `HTTPS_PROXY` in the MCP server's environment for HTTPS destinations, or
`HTTP_PROXY` for HTTP destinations. For a proxy that uses Basic authentication,
include URL-encoded credentials in the proxy URL, for example
`http://username:password@proxy.example.com:8080`. Use `NO_PROXY` for hosts that
should connect directly. With Docker, pass the proxy variables into the
container (for example, `docker run -e HTTPS_PROXY …`).

The scheme in the proxy URL is for the connection to the proxy. With `http://`,
Basic credentials are sent without TLS on that connection even when the
destination uses HTTPS. If your proxy uses a private CA, configure `ca_bundle`
as described below.

## `ca_bundle`


|                          |                      |
| ------------------------ | -------------------- |
| **Environment variable** | `REQUESTS_CA_BUNDLE` |
| **Sensitive**            | No                   |


Path to a custom PEM-format CA certificate bundle for SSL/TLS verification. Required when your organization uses a corporate proxy or internal certificate authority for your on-premise CodeScene instance.

### Supported Environment Variables

The following environment variables are checked in order of precedence:


| Variable             | Description                                           |
| -------------------- | ----------------------------------------------------- |
| `REQUESTS_CA_BUNDLE` | Standard Python/requests CA bundle path (recommended) |
| `SSL_CERT_FILE`      | Alternative CA certificate path                       |
| `CURL_CA_BUNDLE`     | curl-style CA bundle path                             |




### How It Works

The MCP server uses the CA bundle for API calls, CLI analysis, and OAuth:

1. **MCP API calls**: The Rust HTTP client loads the CA certificates directly from the PEM bundle.
2. **Java CLI**: The MCP server converts the PEM bundle to a PKCS12 truststore and configures the CLI JVM to use it.
3. **CLI OAuth helper**: The MCP server passes the same truststore to the CLI through `CS_CERTS` unless `CS_CERTS` is already set explicitly.

This means you only need to configure SSL once — the MCP server handles the rest.

### Example — npx

```json
{
  "servers": {
    "codescene": {
      "type": "stdio",
      "command": "npx",
      "args": ["@codescene/codehealth-mcp"],
      "env": {
        "CS_ACCESS_TOKEN": "your-token-here",
        "CS_ONPREM_URL": "https://your-codescene-instance.example.com",
        "REQUESTS_CA_BUNDLE": "/path/to/your/internal-ca.crt"
      }
    }
  }
}
```



### Example — Static Binary (Homebrew / Windows)

```json
{
  "servers": {
    "codescene": {
      "type": "stdio",
      "command": "cs-mcp",
      "env": {
        "CS_ACCESS_TOKEN": "your-token-here",
        "CS_ONPREM_URL": "https://your-codescene-instance.example.com",
        "REQUESTS_CA_BUNDLE": "/path/to/your/internal-ca.crt"
      }
    }
  }
}
```



### Example — Docker

When using Docker, mount your certificate into the container and set `REQUESTS_CA_BUNDLE` to the path *inside* the container:

```json
{
  "servers": {
    "codescene": {
      "type": "stdio",
      "command": "docker",
      "args": [
        "run", "-i", "--rm",
        "-e", "CS_ACCESS_TOKEN",
        "-e", "CS_ONPREM_URL",
        "-e", "REQUESTS_CA_BUNDLE=/certs/internal-ca.crt",
        "-e", "CS_MOUNT_PATH=/path/to/your/code",
        "--mount", "type=bind,src=/path/to/your/code,dst=/mount/,ro",
        "--mount", "type=bind,src=/path/to/your/certs/internal-ca.crt,dst=/certs/internal-ca.crt,ro",
        "codescene/codescene-mcp"
      ],
      "env": {
        "CS_ACCESS_TOKEN": "your-token-here",
        "CS_ONPREM_URL": "https://your-codescene-instance.example.com"
      }
    }
  }
}
```

> **Note:** The `REQUESTS_CA_BUNDLE` value (`/certs/internal-ca.crt`) must match the destination path in the mount (`dst=/certs/internal-ca.crt`).

If you have multiple certificates or a certificate bundle directory, mount the entire directory instead:

```json
"--mount", "type=bind,src=/etc/ssl/company-certs,dst=/certs,ro"
```



### Notes

- The certificate file must be in PEM format (the standard format with `-----BEGIN CERTIFICATE-----` headers)
- The path must be accessible to the MCP server process (or mounted into the container for Docker)
- If your certificate chain includes intermediate certificates, include them all in the same file



## `enabled_tools`


|                          |                    |
| ------------------------ | ------------------ |
| **Environment variable** | `CS_ENABLED_TOOLS` |
| **Sensitive**            | No                 |


Controls which MCP tools the server exposes to the AI assistant. When set, only the listed tools are registered, subject to feature flags and license restrictions. When unset or empty, all available tools are enabled.

This is useful for reducing token usage by limiting the number of tool descriptions sent to the AI model. Each exposed tool adds to the prompt context, so disabling tools you don't need can lower costs and improve response times.

The `get_config`, `set_config`, and `logout` tools are always enabled and cannot be disabled. Outside Docker, the `login` tool is also always enabled. In Docker, OAuth is unsupported, so the `login` tool and `login` prompt are not registered — use `CS_ACCESS_TOKEN` or `set_config` with `access_token` instead.

Changes to this setting require a server restart to take effect.

### Available tool names

**Standalone tools** — work without a CodeScene API connection:


| Tool name                               | Description                                       |
| --------------------------------------- | ------------------------------------------------- |
| `explain_code_health`                   | Explains the Code Health metric                   |
| `explain_code_health_productivity`      | Explains Code Health productivity impact          |
| `code_health_review`                    | Detailed Code Health review of a file             |
| `code_health_score`                     | Quick numeric Code Health score for a file        |
| `pre_commit_code_health_safeguard`      | Pre-commit check for Code Health regressions      |
| `analyze_change_set`                    | Branch-level Code Health analysis (PR pre-flight) |
| `code_health_refactoring_business_case` | Quantified business case for refactoring          |


**API tools** — require CodeScene Cloud or CodeScene On-prem:


| Tool name                                       | Description                                   |
| ----------------------------------------------- | --------------------------------------------- |
| `select_project`                                | List and select CodeScene projects            |
| `get_architecture_verification`                 | Get Architecture Verification data and Mermaid |
| `generate_architecture_adl`                     | Generate or read ADL text                    |
| `get_architecture_edge_evidence`                | Get references behind an architecture edge   |
| `get_architecture_verification_history`          | Compare architecture violations across analyses |
| `get_architecture_adl_spec`                     | Read the ADL specification                   |
| `list_technical_debt_goals_for_project`         | Technical debt goals for a project            |
| `list_technical_debt_goals_for_project_file`    | Technical debt goals for a specific file      |
| `list_technical_debt_hotspots_for_project`      | Technical debt hotspots for a project         |
| `list_technical_debt_hotspots_for_project_file` | Technical debt hotspots for a specific file   |
| `list_code_health_tasks`                        | Policies, Targets and Tasks of a repository   |
| `list_code_health_work_sessions`               | Active participation in Tasks (experimental) |
| `start_code_health_work_session`               | Start Task participation (experimental)      |
| `heartbeat_code_health_work_session`           | Renew Task participation (experimental)      |
| `code_ownership_for_path`                       | Code ownership lookup for a file or directory |


In standalone mode, the API tools are automatically removed regardless of the `enabled_tools` setting.

`list_code_health_tasks` and all three work-session tools additionally require
`CS_FLAG_OBJECTIVES=true`. An `enabled_tools` allowlist cannot enable them on its
own; when the flag is off, they are also omitted from `get_config`'s available
tool names.

### Examples

To enable only the local Code Health analysis tools (no project-level features):

**Example — npx:**

```json
{
  "servers": {
    "codescene": {
      "type": "stdio",
      "command": "npx",
      "args": ["@codescene/codehealth-mcp"],
      "env": {
        "CS_ACCESS_TOKEN": "your-token-here",
        "CS_ENABLED_TOOLS": "code_health_review,code_health_score,pre_commit_code_health_safeguard,analyze_change_set"
      }
    }
  }
}
```

**Example — Static binary (Homebrew / Windows):**

```json
{
  "servers": {
    "codescene": {
      "type": "stdio",
      "command": "cs-mcp",
      "env": {
        "CS_ACCESS_TOKEN": "your-token-here",
        "CS_ENABLED_TOOLS": "code_health_review,code_health_score,pre_commit_code_health_safeguard,analyze_change_set"
      }
    }
  }
}
```

**Example — Docker:**

```json
{
  "servers": {
    "codescene": {
      "type": "stdio",
      "command": "docker",
      "args": [
        "run", "-i", "--rm",
        "-e", "CS_ACCESS_TOKEN",
        "-e", "CS_ENABLED_TOOLS",
        "-e", "CS_MOUNT_PATH=/path/to/your/code",
        "--mount", "type=bind,src=/path/to/your/code,dst=/mount/,ro",
        "codescene/codescene-mcp"
      ],
      "env": {
        "CS_ACCESS_TOKEN": "your-token-here",
        "CS_ENABLED_TOOLS": "code_health_review,code_health_score,pre_commit_code_health_safeguard,analyze_change_set"
      }
    }
  }
}
```

You can also set this interactively via the AI assistant:

> "Only enable code_health_review, code_health_score, and analyze_change_set"

Or use `set_config` directly:

> "Set enabled_tools to code_health_review,code_health_score,analyze_change_set"

To re-enable all tools, set the value to an empty string:

> "Clear the enabled_tools setting"
