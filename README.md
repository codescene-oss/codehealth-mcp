# CodeHealth MCP Server

[![CodeScene Hotspot Code Health](https://codescene.io/projects/72556/status-badges/hotspot-code-health)](https://codescene.io/projects/72556)
[![CodeScene Average Code Health](https://codescene.io/projects/72556/status-badges/average-code-health)](https://codescene.io/projects/72556)
[![CodeScene System Mastery](https://codescene.io/projects/72556/status-badges/system-mastery)](https://codescene.io/projects/72556)

The **CodeHealth MCP Server** exposes CodeScene's [Code Health](https://codescene.com/product/code-health) analysis as local AI-friendly tools.

This server runs locally and lets AI assistants like GitHub Copilot, Grok Build (Cursor) and Claude Code request Code Health insights directly from your codebase.
The Code Health insights augment the AI prompts with rich content around code quality issues, maintainability problems, and technical debt in general.

The repository also includes a downloadable set of public agent skills in [skills/](skills) for teams that want to reuse CodeHealth MCP workflows in their own agentic pipelines.

## Quick install

[![Install in VS Code][vscode-badge]][vscode-install]
[![Install in Grok Build (Cursor)][cursor-badge]][cursor-install]
[![Download for Claude Desktop][claude-desktop-badge]][claude-desktop-download]
[![Install in LM Studio][lmstudio-badge]][lmstudio-install]

[vscode-badge]: https://img.shields.io/badge/Install_in-VS_Code-007ACC?style=for-the-badge
[vscode-install]: https://vscode.dev/redirect?url=vscode%3Aextension%2Fcodescene.codescene-codehealth-mcp
[vscode-marketplace]: https://marketplace.visualstudio.com/items?itemName=codescene.codescene-codehealth-mcp
[cursor-badge]: https://img.shields.io/badge/Install_in-Grok_Build_%28Cursor%29-181818?style=for-the-badge
[cursor-install]: https://cursor.com/install-mcp?name=codescene&config=eyJjb21tYW5kIjoibnB4IiwiYXJncyI6WyIteSIsIkBjb2Rlc2NlbmUvY29kZWhlYWx0aC1tY3AiXX0%3D
[claude-desktop-badge]: https://img.shields.io/badge/Download_for-Claude_Desktop-B85130?style=for-the-badge
[claude-desktop-download]: https://github.com/codescene-oss/codehealth-mcp/releases/latest/download/codehealth-mcp.mcpb
[lmstudio-badge]: https://img.shields.io/badge/Install_in-LM_Studio-6554C0?style=for-the-badge
[lmstudio-install]: https://lmstudio.ai/install-mcp?name=codescene&config=eyJjb21tYW5kIjoibnB4IiwiYXJncyI6WyIteSIsIkBjb2Rlc2NlbmUvY29kZWhlYWx0aC1tY3AiXX0%3D

**VS Code:** Install the extension to register the server automatically. **Claude Desktop:** Import the `.mcpb` in Extensions settings or [configure the server manually](docs/npm-installation.md#claude-desktop). **Grok Build (Cursor) and LM Studio:** Confirm the `npx` command (requires [Node.js](https://nodejs.org/) 18+).

For Claude Code, Cline, Codex CLI, Devin Desktop, GitHub Copilot CLI, Kiro and OpenCode, [choose your assistant](#choose-your-assistant). To have an agent handle setup, use the [installation skill](skills/installing-and-activating-codehealth-mcp/SKILL.md).

## Getting Started with CodeHealth MCP

After installation, ask your assistant:

> Log me in to CodeScene.

Complete sign-in in your browser, then ask:

> Call CodeHealth MCP's `verify_installation` tool and show me the results.

Look for the tool call in your assistant. If it returns a checklist, the MCP connection works. Check the individual results for authentication, Git and other setup issues.

For **on-prem**, set your instance URL before signing in. For standalone licenses, access tokens or Docker, see [Authentication](docs/authentication.md).

Explore the [available tools](docs/tools.md) and copy the guidance for your license into your repository: [AGENTS-full.md](docs/AGENTS-full.md) for CodeScene Core, [AGENTS-standalone.md](docs/AGENTS-standalone.md) for standalone licenses, or [.amazonq/rules](.amazonq/rules) for Amazon Q.

## Installation

### Choose your assistant

The `npx` commands below require [Node.js](https://nodejs.org/) 18 or later. After setup, [sign in and verify the connection](#getting-started-with-codehealth-mcp).

<details>
<summary><b>Claude Code</b></summary>

Add the CodeScene marketplace and install the plugin:

```
/plugin marketplace add codescene-oss/codehealth-mcp
/plugin install codescene@codescene
```

This installs the MCP server and Code Health skills. Requires [Node.js](https://nodejs.org/) 18 or later.

For the MCP server only, run this in your terminal **instead**:

```bash
claude mcp add codescene -- npx -y @codescene/codehealth-mcp
```

</details>

<details>
<summary><b>Claude Desktop</b></summary>

**Using Amazon Bedrock or another [third-party inference provider](https://claude.com/docs/third-party/claude-desktop/extensions#user-extensions)?** Claude Desktop doesn't support installing `.mcpb` files in this mode. Skip the download and use **Settings → Developer → Edit config** for [manual setup](docs/npm-installation.md#claude-desktop).

[![Download for Claude Desktop][claude-desktop-badge]][claude-desktop-download]

If the direct download is unavailable, choose `codehealth-mcp-{version}.mcpb` from the [latest release](https://github.com/codescene-oss/codehealth-mcp/releases/latest).

1. In Claude Desktop, open **Settings → Desktop app** and select **Manage** next to **Extensions** (older versions: **Settings → Extensions**).
2. Open **Advanced settings** and find **Extension Developer**.
3. Select **Install Extension…**, choose the downloaded `.mcpb` file and follow the prompts.

If **Extensions** isn't available, use **Settings → Developer → Edit config** and follow the [manual setup](docs/npm-installation.md#claude-desktop) instead. This method doesn't use the `.mcpb` file.

</details>

<details>
<summary><b>Cline</b></summary>

In the [Cline extension](https://docs.cline.bot/mcp/mcp-overview), open **MCP Servers → Configure → Configure MCP Servers**. Merge the `codescene` entry into your existing `mcpServers` object:

```json
{
  "mcpServers": {
    "codescene": {
      "command": "npx",
      "args": ["-y", "@codescene/codehealth-mcp"]
    }
  }
}
```

Save the file and check that `codescene` lists tools under **MCP Servers**. To try Cline without a paid API key, select a local model that supports tool calls.

</details>

<details>
<summary><b>Codex CLI</b></summary>

With [Node.js](https://nodejs.org/) 18 or later installed, run:

```bash
codex mcp add codescene -- npx -y @codescene/codehealth-mcp
```

Alternatively, [configure Codex manually](docs/npm-installation.md#codex-cli).

</details>

<details>
<summary><b>Devin Desktop</b></summary>

In the **Agents** window, open [**Customize → MCPs**](https://docs.devin.ai/desktop/devin-local/customizations#mcp-servers). Set **Install MCPs for** to **This computer** and open the MCP configuration file. Merge the `codescene` entry into `mcpServers`, keeping any existing servers:

```json
{
  "mcpServers": {
    "codescene": {
      "command": "npx",
      "args": ["-y", "@codescene/codehealth-mcp"]
    }
  }
}
```

Save the file, refresh the MCP list and confirm `codescene` is enabled. Start a **Devin Local** session and ask it to call `verify_installation`.

</details>

<details>
<summary><b>GitHub Copilot CLI</b></summary>

Add the CodeScene marketplace and install the plugin:

```bash
copilot plugin marketplace add codescene-oss/codehealth-mcp
copilot plugin install codescene@codescene
```

This installs the MCP server and Code Health skills. Requires [Node.js](https://nodejs.org/) 18 or later.

For the [MCP server only](https://docs.github.com/en/copilot/how-tos/copilot-cli/customize-copilot/add-mcp-servers), run this in your terminal **instead**:

```bash
copilot mcp add codescene -- npx -y @codescene/codehealth-mcp
```

Start a new Copilot session and run `/mcp` to check the server. For Copilot Chat in VS Code, use the [VS Code extension][vscode-install] instead.

</details>

<details>
<summary><b>Grok Build (Cursor)</b></summary>

[![Install in Grok Build (Cursor)][cursor-badge]][cursor-install]

Confirm `npx -y @codescene/codehealth-mcp` in the Agents Window or [configure the server manually](docs/npm-installation.md#grok-build-cursor). Both options require [Node.js](https://nodejs.org/) 18 or later.

</details>

<details>
<summary><b>VS Code</b></summary>

[![Install in VS Code][vscode-badge]][vscode-install]

Select **Install** in VS Code. The extension bundles and automatically registers the MCP server. If the button doesn't open VS Code, use the [VS Code Marketplace][vscode-marketplace] or [Open VSX](https://open-vsx.org/extension/codescene/codescene-codehealth-mcp).

</details>

<details>
<summary><b>Kiro (IDE / CLI)</b></summary>

**Recommended for the IDE:** The [CodeScene Code Health power](kiro-power/) bundles the MCP server and the [public skills](skills/). Kiro manages the server for you.

1. Open a project folder in Kiro. Without an open folder, the Powers section is hidden.
2. Open **Kiro Settings** in the activity bar and expand **Powers** below **MCP Servers**.
3. Choose **Add Custom Power** → **Import power from a repository URL**.
4. Paste `https://github.com/codescene-oss/codehealth-mcp/tree/main/kiro-power` and select **Install**.

**Kiro CLI:** For the server and skills, [install the power from a local clone](kiro-power/README.md#kiro-cli). Unlike the IDE, `kiro-cli powers install` accepts a local directory or catalog name, not a repository URL. For the server alone, use `kiro-cli mcp add` below without cloning this repository.

**Manual MCP configuration:** Kiro can also launch CodeHealth MCP locally over stdio using either npx or an installed binary. No remote MCP URL or Kiro `oauth` configuration is needed.

**Choose a configuration scope:**

- **Workspace:** `.kiro/settings/mcp.json` in your project, for project-specific or shared team configuration.
- **User:** `~/.kiro/settings/mcp.json`, for all your workspaces.

Both the IDE and CLI use these files. If the same server name appears in both, the workspace entry takes precedence. Merge the `codescene` entry into any existing `mcpServers` object rather than replacing your other servers.

**Option 1 — npx (requires [Node.js](https://nodejs.org/) 18 or later):**

```json
{
  "mcpServers": {
    "codescene": {
      "command": "npx",
      "args": ["-y", "@codescene/codehealth-mcp"],
      "disabled": false
    }
  }
}
```

The first run downloads and caches the platform-specific binary. The `-y` flag prevents an interactive npm installation prompt.

**Option 2 — installed binary:**

After installing via [Homebrew](docs/homebrew-installation.md), the [Windows installer](docs/windows-installation.md), or [manual download](#installation), use:

```json
{
  "mcpServers": {
    "codescene": {
      "command": "cs-mcp",
      "args": [],
      "disabled": false
    }
  }
}
```

If Kiro cannot find the executable, set `command` to its absolute path (`cs-mcp.exe` on Windows). Escape Windows backslashes in JSON, for example `C:\\tools\\cs-mcp.exe`.

**CLI alternative:** Instead of editing JSON, sign in with `kiro-cli login` if needed, then register the server from your project directory:

```bash
kiro-cli mcp add --name codescene --command npx --args=-y --args "@codescene/codehealth-mcp" --scope workspace
kiro-cli mcp list
kiro-cli mcp status --name codescene
```

Run `kiro-cli` to start a chat. For user-level configuration, use `--scope global`. For an installed binary, use `--command cs-mcp` and omit both `--args` options.

**Custom agents:** You can also define the same `mcpServers` object directly in an agent configuration under `.kiro/agents/` or `~/.kiro/agents/`. Agent entries override workspace and user entries with the same server name. Set `"includeMcpJson": true` to inherit servers from the shared MCP configuration files, and include `"@codescene"` in the agent's `tools` list if you restrict tool access. See Kiro's [agent configuration reference](https://kiro.dev/docs/custom-agents/configuration-reference/).

**Connect and authenticate:**

1. In the IDE, open the Command Palette and run **Kiro: Open workspace MCP config (JSON)** or **Kiro: Open user MCP config (JSON)**. Save the configuration, then check the MCP servers tab in the Kiro panel. In CLI chat, use `/mcp` to check the connection.
2. Ask Kiro to *"Log me in to CodeScene"* so it calls the server's `login` tool and opens the browser sign-in flow. For standalone tokens, PATs, or on-prem instances, see [Authentication](docs/authentication.md).
3. Verify with a request such as *"Use CodeHealth MCP to review `/absolute/path/to/source-file.rs`."*

For token-based authentication, add `"env": { "CS_ACCESS_TOKEN": "${CS_ACCESS_TOKEN}" }` to the server entry and make the variable available to Kiro. In the IDE, approve its expansion when prompted or add it to **Mcp Approved Env Vars**. Never commit credentials. Leave `CS_ACCESS_TOKEN` unset when using OAuth login.

Tool calls remain subject to Kiro's permissions; review tools before adding any to `autoApprove`. For configuration details and troubleshooting, see the [Kiro MCP documentation](https://kiro.dev/docs/mcp/configuration/) and our [Configuration Options](docs/configuration-options.md).

</details>

<details>
<summary><b>LM Studio</b></summary>

[![Install in LM Studio][lmstudio-badge]][lmstudio-install]

Open the link in [LM Studio](https://lmstudio.ai/docs/app/mcp) and approve `npx -y @codescene/codehealth-mcp`. Load a local model that supports tool calls and enable `codescene` in the **Program** sidebar.

For manual setup, choose **Program → Install → Edit mcp.json** and merge the `codescene` entry from the [manual configuration](docs/npm-installation.md#grok-build-cursor). LM Studio uses the same JSON format.

</details>

<details>
<summary><b>OpenCode CLI (v2)</b></summary>

Run these commands in your project directory to [register and check the local server](https://opencode.ai/docs/mcp-servers/):

```bash
opencode mcp add codescene -- npx -y @codescene/codehealth-mcp
opencode mcp list
```

Check that `codescene` is connected. In OpenCode, use `/models` to select an available free model that supports tool calls.

</details>

### Alternative installation methods

<details>
<summary><b>NPM / npx (macOS, Linux, Windows)</b></summary>

Run the MCP server directly with npx (no install needed):

```bash
npx @codescene/codehealth-mcp
```

Or install globally:

```bash
npm install -g @codescene/codehealth-mcp
```

The first run automatically downloads the correct platform-specific binary for your system and caches it for future use. Requires [Node.js](https://nodejs.org/) 18 or later.

📖 **[Full installation & integration guide](docs/npm-installation.md)**

</details>

<details>
<summary><b>Homebrew (macOS / Linux)</b></summary>

```bash
brew tap codescene-oss/codehealth-mcp https://github.com/codescene-oss/codehealth-mcp
brew trust codescene-oss/codehealth-mcp
brew install cs-mcp
```

📖 **[Full installation & integration guide](docs/homebrew-installation.md)**

</details>

<details>
<summary><b>Windows</b></summary>

For VS Code / GitHub Copilot, the [CodeHealth MCP extension][vscode-install] bundles and automatically configures the server without a separate PowerShell installation.

Run this in PowerShell:

```powershell
irm https://raw.githubusercontent.com/codescene-oss/codehealth-mcp/main/install.ps1 | iex
```

After installing, fully quit and reopen your AI assistant or IDE (including all VS Code windows) so it picks up the updated PATH, then configure the MCP server using the guide below. Restarting only the MCP server or an integrated terminal does not refresh VS Code's PATH. The guide also includes a VS Code configuration that uses the executable path directly and avoids this PATH requirement.

📖 **[Full installation & integration guide](docs/windows-installation.md)**

</details>

<details>
<summary><b>Manual Download</b></summary>

Download the latest binary for your platform from the [GitHub Releases page](https://github.com/codescene-oss/codehealth-mcp/releases):

- **macOS:** `cs-mcp-macos-aarch64.zip` (Apple Silicon) or `cs-mcp-macos-amd64` (Intel)
- **Linux:** `cs-mcp-linux-aarch64.zip` or `cs-mcp-linux-amd64`
- **Windows:** `cs-mcp-windows-amd64.exe`

After downloading, make it executable and optionally add it to your PATH:

```bash
chmod +x cs-mcp-*
mv cs-mcp-* /usr/local/bin/cs-mcp
```

You can also [build a static executable from source](docs/building-executable-locally.md).

</details>

<details>
<summary><b>Docker</b></summary>

> [!WARNING]
> The Docker distribution is being retired. From October 1 through December 31, 2026, Docker images will be released only for bug fixes. No Docker images will be released after December 31, 2026. Migrate to [NPM / npx](docs/npm-installation.md), [Homebrew](docs/homebrew-installation.md), the [Windows installer](docs/windows-installation.md), or another installation option above.

```bash
docker pull codescene/codescene-mcp
```

📖 **[Full installation & integration guide](docs/docker-installation.md)** | [Build the Docker image locally](docs/building-docker-locally.md)

</details>

---

## Use Cases

> [!TIP]
> Watch the [demo video of the CodeHealth MCP](https://www.youtube.com/watch?v=AycLVxKmVSY).

> [!NOTE]
> CodeHealth MCP comes with a set of [example prompts](.github/prompts), agent guidance files to capture the key use cases, and a downloadable set of public [skills](skills). Copy the agent guidance that matches your license — [AGENTS-full.md](docs/AGENTS-full.md) for CodeScene Core users or [AGENTS-standalone.md](docs/AGENTS-standalone.md) for standalone users — and any relevant skills to your own repository.

With the CodeHealth MCP Server in place, your AI tools can:

### Safeguard AI-Generated Code
Prevent AI from introducing technical debt by flagging maintainability issues like complexity, deep nesting, low cohesion, etc.

### Uplift Unhealthy Code for AI Readiness
AI refactoring quality improves when code is modular and easy to reason about. The MCP server gives your assistant concrete guidance to get there:

- run focused Code Health reviews,
- identify the specific design issues to address,
- refactor in small, measurable steps, and
- verify progress with updated Code Health scores.

This workflow works with MCP alone and is often enough to safely improve legacy code.

### Make Targeted Refactoring  
AI tools can refactor code, but they lack direction on *what* to fix and *how to measure* if it helped.  
The Code Health tools solve this by giving AI assistants precise insight into design problems, as well as an objective way to assess the outcome: **did the Code Health improve?**

### Understand Existing Code Before Acting
Use Code Health reviews to inform AI-driven summaries, diagnostics, or code transformations based on **real-world cognitive and design challenges**, not just syntax.

### Review MCP Safeguard Impact
Ask your AI assistant to show your MCP usage overview to see Code Health uplifts, prevented degradations, and the scope and quality of your latest 250 MCP events. Supported clients display an interactive dashboard; other clients receive a Markdown summary. This API-connected feature requires a CodeScene Core account and is not available with a standalone license. See [`show_mcp_usage_overview`](docs/tools.md#show_mcp_usage_overview) for details.

## Frequently Asked Questions

<details>

<summary>Do I need a CodeScene account to use the MCP?</summary>

The full feature set — including hotspots, technical debt goals, and code ownership — requires a [CodeScene subscription](https://codescene.com/pricing). Authenticate by asking your AI Assistant to login to CodeScene, or use the login too. Alternatively, use your CodeScene instance to create the `CS_ACCESS_TOKEN` which activates the MCP.
The MCP supports both CodeScene Cloud and CodeScene on-prem.

For local Code Health analysis without a CodeScene subscription, you can use the standalone [CodeHealth MCP](https://codescene.com/early-access-codescene-mcp-server).

</details>

<details>

<summary>How does the MCP Server keep my code private and secure?</summary>

The CodeHealth MCP Server runs fully locally. All analysis — including Code Health scoring, delta reviews, and business-case calculations — is performed on your machine, against your local repository.
No source code or analysis data is sent to cloud providers, LLM vendors, or any external service.

Analysis results (e.g. hotspots and technical debt goals) are fetched via REST from your own CodeScene account using a secure token.

For complete details, please see CodeScene's full [privacy and security documentation](https://codescene.com/policies).

</details>

<details>

<summary>Can I use any LLM as the backbone for CodeHealth MCP?</summary>

CodeHealth MCP can work with any model your AI assistant supports, but we strongly recommend choosing a frontier model when your assistant offers a model selector (as in tools like GitHub Copilot). 

Frontier models -- such as Claude Sonnet -- deliver far better rule adherence and refactoring quality, while legacy models like GPT-4.1 often struggle with MCP constraints. 
For a consistent, high-quality experience, select the newest available model.

</details>

<details>

<summary>I have multiple repos — how do I configure the MCP?</summary>

Since you have to provide a mount path for Docker, you can either have a MCP configuration per project (in VS Code that would be a `.vscode/mcp.json` file per project, for example) or you can mount a root directory within which all your projects are and then just use that one configuration instead.

</details>

<details>

<summary>Why does IntelliJ give a wrong path to the MCP server?</summary>

In our testing we've seen that IntelliJ's AI Assistant sometimes gives a wrong path to the CodeHealth MCP server. 
From what we can tell, it seems to have nothing to do with the MCP server itself, but rather with IntelliJ's AI Assistant, which 
seems to hallucinate parts of the path some of the time. We're still investigating this issue and will update this section once we have more information.

</details>

<details>

<summary>How do I configure custom SSL certificates?</summary>

If your organization uses an internal CA (Certificate Authority), set the `REQUESTS_CA_BUNDLE` environment variable to point to your CA certificate file (PEM format). The MCP server automatically configures SSL — you only need to set it once.

The MCP also supports `SSL_CERT_FILE` and `CURL_CA_BUNDLE` as alternatives.

For detailed configuration examples (including Docker certificate mounting), see [Configuration Options — SSL/TLS](docs/configuration-options.md#ca_bundle).

</details>

<details>

<summary>How do I disable the version update check?</summary>

The MCP server periodically checks GitHub for newer releases and shows a "VERSION UPDATE AVAILABLE" banner when your version is outdated. This check runs in the background and never blocks tool responses, but in network-restricted environments you may want to disable it entirely.

Set the `CS_DISABLE_VERSION_CHECK` environment variable to any non-empty value (e.g. `1`). For setup details, see [Configuration Options — Version Check](docs/configuration-options.md#disable_version_check).

</details>

## Building from Source

The MCP server is written in Rust. To build from source:

```bash
cargo build --release
```

The binary is produced at `target/release/cs-mcp`.

For more details, see:

- [Building a static executable locally](docs/building-executable-locally.md)
- [Building a static Linux executable with musl](docs/building-linux-executable-with-docker.md)
- [Building the Docker image locally](docs/building-docker-locally.md)
