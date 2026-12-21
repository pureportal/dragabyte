# MCP

Dragabyte runs an MCP server over stdio for agents on the same computer:

```text
dragabyte-cli mcp
```

The Windows installers add it to `%APPDATA%\PurePortal\mcp-servers.json`, so Machdoch lists Dragabyte under Detected; uninstalling removes it. `dragabyte-cli mcp install` and `dragabyte-cli mcp uninstall` do the same by hand.

## Connecting

**Agents** in the app has Connect an agent: Open in Machdoch, Add to VS Code, Add to Cursor, and the setup for Claude Code, Codex CLI and an `mcpServers` snippet to copy.

The server acts for the local user; it has no sign-in, scopes or tokens.

## Tools

[MCP tools](mcp-tools.md) lists every tool. `delete_item` moves an item to the recycle bin and asks the user to confirm first.

Dragabyte has no prompts, views or events.
