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
