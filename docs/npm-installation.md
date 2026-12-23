# Installing CodeHealth MCP Server via NPM

You can install and run the CodeHealth MCP Server using `npx` on macOS, Linux, and Windows. This is the quickest way to get started — no manual downloads or package managers required.

## Prerequisites

- [Node.js](https://nodejs.org/) 18 or later
- A CodeScene account with an active license (see [Authentication](authentication.md))

## Quick Start

Run the MCP server directly with npx (no install needed):

```bash
npx @codescene/codehealth-mcp
```

The first run automatically downloads the correct platform-specific binary for your system and caches it for future use.

## Supported Platforms

| Platform       | Architecture |
|----------------|--------------|
| macOS          | ARM64 (Apple Silicon) |
| macOS          | AMD64 (Intel) |
| Linux          | ARM64 |
| Linux          | AMD64 |
| Windows        | AMD64 |

## Integration with AI Assistants

After installing, configure your AI assistant to use `npx @codescene/codehealth-mcp` as the command.

> **Tip:** Once connected, ask your AI Assistant to log in, or use the login tool. you can configure your optional access token and other settings by simply asking your AI assistant — for example, *"Set my CodeScene access token to cs_abc123"*. See [Configuration Options](configuration-options.md) for all available settings.

### Claude Code

```bash
claude mcp add codescene -- npx -y @codescene/codehealth-mcp
```

### VS Code / GitHub Copilot

Add to your VS Code `settings.json` or `.vscode/mcp.json`:

```json
{
  "servers": {
    "codescene": {
      "type": "stdio",
      "command": "npx",
      "args": ["@codescene/codehealth-mcp"]
    }
  }
}
```

### Grok Build (Cursor)

Use the [Grok Build (Cursor) install button](../README.md#quick-install) or configure the server manually below.

Add to your project-level `.cursor/mcp.json` file, or `~/.cursor/mcp.json` for global configuration:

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

You can also manage MCP servers under **Customize** in the [Grok Build Agents Window](https://docs.grok.com/build/agents-window/mcp).

### Codex CLI

```bash
codex mcp add codescene -- npx -y @codescene/codehealth-mcp
```

Alternatively, configure `~/.codex/config.toml`:

```toml
[mcp_servers.codescene]
command = "npx"
args = ["-y", "@codescene/codehealth-mcp"]
```

### Kiro

Create a `.kiro/settings/mcp.json` file in your project, or use `~/.kiro/settings/mcp.json` for user-level configuration. Both Kiro IDE and CLI use these files:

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

See [Kiro setup in the README](../README.md#installation) for CLI registration, native binaries, custom agents, authentication, and verification.

### Claude Desktop

In Claude Desktop, open **Settings → Developer → Edit config**. Merge the `codescene` entry below into `mcpServers` in `claude_desktop_config.json`, keeping any other servers and settings. The usual locations are:
- **macOS:** `~/Library/Application Support/Claude/claude_desktop_config.json`
- **Windows:** `%APPDATA%\Claude\claude_desktop_config.json`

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

Save the configuration, fully quit Claude Desktop (including the system tray on Windows), then reopen it and check **Settings → Developer → Local MCP servers**.

### Amazon Q CLI

```bash
q mcp add --name codehealth-mcp --command npx --args '["@codescene/codehealth-mcp"]'
```

## Configuration

For additional configuration — including CodeScene on-prem, custom SSL/TLS certificates, and more — see [Configuration Options](configuration-options.md).

### Custom Download URL

For air-gapped or mirrored environments:

```bash
CS_MCP_DOWNLOAD_BASE_URL=https://your-mirror.example.com npx @codescene/codehealth-mcp
```

## Troubleshooting

### npx not found

Ensure Node.js 18+ is installed and `npx` is available in your PATH:

```bash
node --version   # Should be v18 or later
npx --version
```
