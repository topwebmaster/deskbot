---
title: Deskbot control panel architecture
status: implementation guide
version: 0.1.0
---

# Control panel architecture

The Deskbot panel is a local Tauri 2 application with a React/TypeScript
frontend. It is an administrative control plane, not an MCP client and not a
security boundary against another process running as the same Unix user.

## User-visible areas

The application always exposes four top-level screens:

1. **Status** displays daemon, platform adapter, accessibility, and session
   health. Integration enablement is a separate explicit action.
2. **Permissions** edits allowlist rules. Production validation remains in the
   daemon; the UI must display server errors instead of duplicating policy.
3. **Connections** displays kernel-observed peer PID/executable separately from
   any self-reported, unverified client label.
4. **Logs** displays only the bounded, redacted audit view returned through
   control IPC. The WebView never reads audit files directly.

Russian and English are equally supported product locales. Error, loading,
empty, confirmation, and lifecycle states must be localized before release.

## Typed boundary

`ui/src/control/types.ts` defines the UI-facing `ControlClient`. The browser
development build uses `MockControlClient`; the packaged application selects
`TauriControlClient`, whose only power is invoking explicitly registered Rust
commands. Mock mode is visibly identified and never changes operating-system
state.

The Rust commands currently return truthful unavailable/empty state. They do
not claim daemon health and do not implement enablement until root integrates a
client for the normative control IPC contract. The integration must preserve
these frontend method names:

| Tauri command | Control operation | Required failure behavior |
|---|---|---|
| `control_status` | health snapshot | Return typed unavailable/degraded state |
| `control_list_permissions` | rule list | Reject invalid/config-unavailable state |
| `control_save_permissions` | atomic rule replacement | Show server validation; never retain an optimistic success |
| `control_list_connections` | authenticated socket peers | Keep reported client metadata marked unverified |
| `control_list_audit` | bounded redacted tail | Enforce server-side maximum regardless of UI limit |
| `control_enable_integration` | explicit onboarding workflow | Return an enum outcome; never run arbitrary commands from UI input |

Generated bindings should eventually replace the handwritten duplicate types.
The root integrator owns protocol generation and shared schemas.

## WebView security posture

- CSP permits bundled resources and the Tauri IPC transport only.
- Remote navigation, frames, objects, forms, and remote assets are absent.
- Release devtools are disabled.
- The capability file grants `core:default` only to the `main` window.
- No shell, filesystem, HTTP, clipboard, opener, or process plugin is linked.
- Titles, accessibility names, executable paths, reported client names, and log
  values are rendered as React text, never injected HTML.
- Sensitive input values do not belong in these control-plane DTOs.

Before release, test a malicious corpus containing HTML, script-like text,
bidirectional controls, terminal escapes, large strings, and prompt injection.
The daemon remains responsible for size limits and redaction.

## Window and tray lifecycle

Closing the window hides it. The tray action **Show Deskbot** restores and
focuses it. **Quit panel** exits only the panel; it must not stop the daemon,
disable accessibility, or alter the GNOME extension. Service lifecycle remains
explicit and separate.

## Current limitations

- The production control socket adapter is not linked yet.
- The browser preview is structural evidence only, not installed behavior.
- The GUI binary and Debian package have not yet been compiled or installed in
  the current environment.
- Icons and signed/reproducible release metadata remain release work.

