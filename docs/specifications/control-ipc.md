---
title: Control IPC v1
status: normative
version: 1
---

# Control IPC v1

The control socket is `$XDG_RUNTIME_DIR/deskbot-control.sock`, mode `0600`, with
the same framing and peer authentication as agent IPC. It exposes health,
allowlist editing, connection registry, redacted audit tail, and explicit
integration enablement. It never accepts arbitrary shell commands, paths, URIs,
argv, or environment variables.

