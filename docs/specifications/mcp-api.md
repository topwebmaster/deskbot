---
title: Deskbot MCP API
status: normative
version: 1
compatibility: additive-only within v1
---

# MCP API v1

`/usr/bin/deskbot-mcp` uses MCP stdio. Stdout contains only one-line UTF-8
JSON-RPC messages; diagnostics go to stderr. The adapter declares tool support
and exposes: `deskbot_list_windows`, `deskbot_list_applications`, `deskbot_get_state`,
`deskbot_interact`, `deskbot_focus_app`, `deskbot_launch_app`, and
`deskbot_wait`.

The machine-readable argument contract is
[`schemas/mcp-tools.schema.json`](schemas/mcp-tools.schema.json). The runtime
validates the same allowlisted fields before opening the daemon socket; the
daemon must validate them again before orchestration.

All output uses the documented result envelope and `structuredContent`. Expected
tool failures use `isError: true` rather than JSON-RPC protocol errors. Tool
schemas reject unknown fields. Read tools carry read-only annotations; side
effects are non-destructive but never marked read-only. Interaction, focus, and
launch require idempotency keys. Wait timeout is at most 30 seconds.

`deskbot_list_applications` is a read-only, bounded catalog of desktop
applications. Its normative output and privacy contract is
[Installed application inventory v1](installed-applications.md).
It takes no arguments: the server selects the fail-closed disclosure scope.
Without separate inventory consent, the result contains only applications
already authorized by model-plane policy and may truthfully be empty.

The interact schema accepts only `window_id`, `generation`, opaque `ref`, tagged
semantic operation, and idempotency key. It never accepts a locator, coordinate,
key sequence, native handle, provider action name/index, executable, argv, URI,
environment, or shell text. `invoke` contains only `type: "invoke"`; the opaque
ref selects the exact provider-published action.

Compatibility: optional output fields and new tools may be added during v1;
clients must ignore unknown tools and output fields. A new tool does not grant
new permissions: its authorization gate defaults to denied. Required input,
field meaning, tool removal or rename, or error meaning requires a new major
contract.
