---
title: Control IPC v1
status: normative
version: 1
---

# Control IPC v1

Machine-readable response schema: [control-status-v1.schema.json](schemas/control-status-v1.schema.json).

The control socket is `$XDG_RUNTIME_DIR/deskbot-control.sock`, mode `0600`, with
the same framing and peer authentication as agent IPC. It exposes health,
allowlist editing, connection registry, redacted audit tail, and explicit
integration enablement. It never accepts arbitrary shell commands, paths, URIs,
argv, or environment variables.

Control methods remain callable while model-plane work is closed. Every method
uses IPC version 1 and the common result envelope. Unknown parameters are
rejected for mutating methods; output types are camel-case where specified by
`deskbot-protocol`. Additive read-only output fields are compatible within v1.
New mutating fields/methods, weaker validation, or expanded authority require an
RFC because the control plane is a security boundary.

| Method | Parameters | Result | Side effect |
|---|---|---|---|
| `status` | none | five component health values and platform | none |
| `get_inventory_consent` | none | `enabled`, effective `scope` | none |
| `set_inventory_consent` | `enabled: boolean` | persisted effective consent | policy epoch/ref/wait invalidation |
| `list_permissions` | none | complete permission-rule array | none |
| `save_permissions` | complete `rules` array | null | atomic config replacement and epoch invalidation |
| `enable_integration` | none | enablement state/detail | daemon method observes only; Tauri adapter may perform explicit fixed commands |
| `list_connections` | none | active same-UID socket connections | none |
| `list_audit` | optional `limit`, clamped to 1000 | newest redacted audit rows | none |

## `status`

`status` is a read-only control-plane method with no parameters. It remains
available when the model plane is closed so the settings window can explain
the failure. Its response contains no application, window, process, or
accessibility-tree metadata.

The result contains `daemon`, `extension`, `accessibility`, `session`, and
`mcp` components. Every component has a stable state from `ready`, `degraded`,
`disabled`, or `unavailable`, plus an operator-facing detail string. `platform`
identifies the concrete tested adapter environment. A green `ready` state is
reported only from current evidence: a responding control socket, a GNOME
extension bus owner verified as GNOME Shell, the accessibility setting, a
fresh fail-closed session reconciliation, and the agent socket owned by the
responding daemon.

The method does not enable integration and does not imply that any application
is authorized. Lock, transitioning, and unknown session states remain visible
to the operator but never permit model-plane calls.

## Permissions and inventory consent

Permission rules use alias, optional identity selectors, optional launch
desktop ID, and `read`/`act`/`launch` booleans. Validation follows
[configuration v1](configuration.md): all provided selectors are ANDed,
`read`/`act` needs strong executable/Snap/Flatpak evidence, and `act` implies
`read`. Saving is all-or-nothing. A rejected replacement leaves no partially
published rule set; invalid disk configuration closes model-plane rather than
silently retaining old authority.

Installed-inventory consent is deliberately separate from permissions:

```json
{"enabled":true}
```

Success:

```json
{"ok":true,"data":{"enabled":true,"scope":"installed_inventory"}}
```

The daemon persists the flag and invalidates the policy epoch before returning.
The MCP client cannot call either consent method or select a scope in a tool.

## Enablement boundary

The daemon's `enable_integration` method only reports `already_enabled` when the
GNOME owner and accessibility setting are currently available; otherwise it
returns `manual_steps_required`. The desktop Tauri adapter is the only component
that may, after the user presses the explicit enable button, run fixed commands:
`systemctl --user enable --now deskbotd.service`,
`gnome-extensions enable deskbot@deskbot`, and the fixed GNOME accessibility
setting. No command text or identifier comes from IPC or WebView content.

The result distinguishes `enabled`, `already_enabled`, `requires_restart`, and
`manual_steps_required`. `requires_restart` is used when a running GNOME Shell
has not discovered a newly installed system extension; it is not a blanket
logout requirement for ordinary enablement.

## Connections and audit

Connection rows are local diagnostic metadata: random connection ID, plane kind,
kernel peer PID, `/proc` executable, connection timestamp, and optional
unverified reported client. They never authorize a peer and never enter MCP.
Short-lived MCP calls may disappear before the panel refreshes; an empty array
means no connection is active at that instant, not that MCP has never been used.

Audit rows contain ID, timestamp, level, optional authorized alias, operation,
and outcome. They contain no title, node name/value, opaque ref, selector,
native handle, or text/select payload. Audit read failure is
`AUDIT_UNAVAILABLE`, not an empty successful list.

Negative example: `set_inventory_consent` with `{"enabled":true,"scope":"installed_inventory"}`
is rejected because `scope` is output-only and would duplicate security-policy
meaning.
