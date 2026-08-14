---
title: Deskbot MCP API
status: normative
version: 1
compatibility: additive-only within v1
---

# MCP API v1

`/usr/bin/deskbot-mcp` uses MCP `2025-06-18` over stdio. Stdout contains only
one-line UTF-8 JSON-RPC messages; diagnostics go to stderr. The adapter exposes
seven tools: `deskbot_list_applications`, `deskbot_list_windows`,
`deskbot_get_state`, `deskbot_interact`, `deskbot_focus_app`,
`deskbot_launch_app`, and `deskbot_wait`.

The machine-readable argument contract is
[`schemas/mcp-tools.schema.json`](schemas/mcp-tools.schema.json). The runtime
validates the same allowlisted fields before opening the daemon socket; the
daemon must validate them again before orchestration.

All tool output uses the result envelope in `structuredContent` and repeats the
same JSON as text content for generic MCP clients. Expected Deskbot failures set
`isError: true`; malformed JSON-RPC, unknown methods/tools, and invalid argument
shape remain JSON-RPC errors. Tool schemas reject unknown fields. Read tools
carry read-only annotations. Interaction, focus, and launch require UUID
idempotency keys; one key and request fingerprint is retained for ten minutes
in a bounded 1024-entry cache. Reusing a key with different parameters fails.

The daemon applies token buckets by authenticated peer PID: reads are 20/s with
burst 40, interaction/focus are 5/s with burst 10, and launch is 2/min with
burst 2. `RATE_LIMITED` supplies `retry_after_ms`. MCP sends a 30-second daemon
deadline for ordinary calls. Wait uses its requested timeout plus one second of
transport margin, while the semantic worker enforces the stricter two-second
action deadline.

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
ref selects the exact provider-published action. Text/select payloads and wait
titles are additionally bounded to 4096 UTF-8 encoded bytes; JSON Schema
`maxLength` remains an interoperable code-point bound but does not replace the
runtime byte check.

## Tool semantics

| Tool | Preconditions | Successful postcondition | Privacy class |
|---|---|---|---|
| `deskbot_list_applications` | valid config, confirmed unlocked, disclosure chosen by server | bounded safe catalog; no launch or window access | user-visible application display metadata |
| `deskbot_list_windows` | confirmed unlocked and policy `read` | current authorized windows only; blocked focus is omitted | authorized title/workspace/backend |
| `deskbot_get_state` | authorized explicit window, or currently focused authorized window | bounded generation with safe nodes and exact operation-bound refs | authorized accessibility content; protected value absent |
| `deskbot_interact` | policy `act`, current generation/ref, advertised matching operation | one semantic provider operation accepted/confirmed, with operation ID on uncertainty | input text is sensitive and absent from audit/diagnostics |
| `deskbot_focus_app` | one of `window_id` or alias, authorized `read` | success only after actual focus is observed | target alias or opaque public window ID |
| `deskbot_launch_app` | alias with policy `launch` | GIO accepted the desktop-entry request; `accepted` is not readiness | alias only; no desktop ID/argv/path/URI |
| `deskbot_wait` | previously authorized window and exactly one predicate | returns `matched: true`; timeout never returns false success | predicate may contain an authorized title |

Launch requests for the same alias accepted during the daemon's ten-second
coalescing window return `accepted: true, coalesced: true`; this avoids duplicate
launches but does not claim a window is ready. Readiness must be observed using
authorized window inventory and wait/state calls.

`deskbot_wait.condition` is an externally tagged, exactly one-key object:

```json
{"focused": true}
```

```json
{"minimized": false}
```

```json
{"title_equals": "Calculator"}
```

```json
{"window_unavailable": true}
```

`timeout_ms` defaults to and cannot exceed 30000. A matched result is
`{"window_id":"...","matched":true}`. A policy epoch change makes the target
unavailable; a non-unlocked session returns `SESSION_LOCKED`; provider loss is
`PLATFORM_UNAVAILABLE`; saturation of the global 64-wait semaphore is
`RATE_LIMITED`; cancellation or elapsed timeout is `DEADLINE_EXCEEDED`.

MCP `notifications/cancelled` is correlated to the active JSON-RPC request and
forwarded to the daemon's request UUID. Cancellation of a wait is guaranteed
before a successful wait response. For a dispatched side effect, clients must
honor `OUTCOME_UNKNOWN` and its `operation_id`; cancellation is never evidence
that the application did not change.

## Examples

Positive read-only wait call:

```json
{"jsonrpc":"2.0","id":7,"method":"tools/call","params":{"name":"deskbot_wait","arguments":{"window_id":"public-window","condition":{"focused":true},"timeout_ms":5000}}}
```

Negative interaction input, rejected before daemon dispatch because a locator
and provider action name are not part of the contract:

```json
{"jsonrpc":"2.0","id":8,"method":"tools/call","params":{"name":"deskbot_interact","arguments":{"window_id":"public-window","locator":"button/Save","operation":{"type":"invoke","action":"press"}}}}
```

## Error mapping

The normative registry is [errors.md](errors.md). Unknown, revoked, blocked,
weakly identified, or malformed target-bearing inputs map to indistinguishable
`TARGET_UNAVAILABLE` where target existence could otherwise leak. Accessibility
binding ambiguity and unsupported accessibility are reported only after the
already-authorized window boundary. `STALE_SNAPSHOT` guarantees no action was
dispatched for that stale ref. `DEADLINE_EXCEEDED` is guaranteed no-dispatch
only when it explicitly says the deadline elapsed before dispatch;
`OUTCOME_UNKNOWN` always carries an operation ID.

Compatibility: optional output fields and new tools may be added during v1;
clients must ignore unknown tools and output fields. A new tool does not grant
new permissions: its authorization gate defaults to denied. Required input,
field meaning, tool removal or rename, or error meaning requires a new major
contract.
