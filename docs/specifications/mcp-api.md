---
title: Deskbot MCP API
status: normative
version: 1
compatibility: additive-only within v1
---

# MCP API v1

`/usr/bin/deskbot-mcp` uses MCP stdio. Stdout contains only one-line UTF-8
JSON-RPC messages; diagnostics go to stderr. The adapter declares tool support
and exposes exactly: `deskbot_list_windows`, `deskbot_get_state`,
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

The interact schema accepts only `window_id`, `generation`, opaque `ref`, tagged
semantic operation, and idempotency key. It never accepts a locator, coordinate,
key sequence, native handle, provider action name/index, executable, argv, URI,
environment, or shell text. `invoke` contains only `type: "invoke"`; the opaque
ref selects the exact provider-published action.

Compatibility: optional output fields may be added during v1; required input,
field meaning, tool removal, or error meaning requires a new major contract.
