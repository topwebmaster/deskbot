---
title: Agent IPC v1
status: normative
version: 1
---

# Agent IPC v1

Socket: `$XDG_RUNTIME_DIR/deskbot.sock`; mode `0600`; peer UID verified with
`SO_PEERCRED`. Frames are four-byte big-endian length followed by UTF-8 JSON,
with a hard 1 MiB limit. Each request carries UUID, protocol version, absolute
deadline, plane, method, and parameters. Partial, oversized, malformed, slow,
expired, and over-concurrency clients are rejected without dispatch.

```json
{
  "meta": {
    "request_id": "2f413671-843d-447a-8baa-21a13b99566b",
    "protocol_version": 1,
    "deadline_unix_ms": 1786680000000
  },
  "plane": "agent",
  "method": "deskbot_list_windows",
  "params": {}
}
```

The response echoes the request UUID and contains the same result envelope as
MCP:

```json
{"request_id":"2f413671-843d-447a-8baa-21a13b99566b","result":{"ok":true,"data":{"windows":[],"focused_window_id":null}}}
```

The control socket uses the same frame and metadata types with `plane` set to
`control`; cross-plane requests are rejected. Version 1 allows additive output
fields and new denied-by-default methods. Changing framing, field meaning,
authentication, required input, or deadline semantics requires a new protocol
version.

Cancellation is an internal agent method with
`{"request_id":"<active UUID>"}` and is normally emitted by the MCP adapter
after `notifications/cancelled`. An unknown/already-completed UUID is an
idempotent successful no-op. Waiters observe cancellation as
`DEADLINE_EXCEEDED`. A timeout before dispatch is guaranteed
`DEADLINE_EXCEEDED`; after side-effect dispatch uncertainty is
`OUTCOME_UNKNOWN` with an operation ID. No request may extend its original
absolute deadline.

The runtime directory must be a real directory owned by the daemon effective
UID with no group/other permission bits. Peer credentials are compared with the
effective UID, not an environment-selected directory owner. The current
runtime limits each plane to 64 concurrent connections, 128 requests per
connection, and five seconds to receive each complete frame. Wait operations
hold one of 64 global permits and one of 16 permits for the authenticated peer
PID. RAII guards release both counts on success, error, timeout, cancellation,
or task teardown; a fresh MCP socket cannot evade the peer-PID ceiling.

Read, side-effect, and launch token buckets are keyed by authenticated peer PID,
not a model-reported client name. Buckets are bounded to 1024 active peer/class
entries and evict ten-minute-idle entries. The connection registry may expose
the kernel PID, `/proc` executable and connection time to the local control
plane; an optional reported client name is explicitly unverified. None of
these fields enter MCP.

## Failure and privacy rules

- A wrong UID is disconnected before a request is decoded.
- An unsafe runtime directory or existing non-socket path prevents daemon
  startup; Deskbot does not repair or follow it.
- Zero-length, oversized, malformed JSON and EOF-mid-frame inputs are protocol
  failures and never reach application authorization.
- Model-plane lock/config gates run before tool orchestration. Cancellation is
  exempt from the model-plane lock gate so an already active request can still
  be stopped.
- Agent frames may contain sensitive `set_text`/`select` values in memory while
  in flight. They are never copied to audit, connection registry, control
  status, diagnostic messages, or release evidence.

The socket mode and peer credential check protect against other local users.
They are not a sandbox against root or malicious code already running as the
same UID. This trust limit is normative and must not be described as process
isolation.

Negative example: a request declaring `plane: "control"` on
`deskbot.sock` receives an `INTERNAL_ERROR` unsupported-contract envelope and
causes no control or agent operation.
