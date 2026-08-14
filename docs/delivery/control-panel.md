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
   daemon; the UI must display server errors instead of duplicating policy. A
   distinct switch controls whether the LLM may see the bounded catalog of all
   user-visible installed applications. This disclosure is separate from
   `read`, `act`, and `launch` authorization.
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

Rust commands use the normative versioned control IPC contract. Integration
enablement has one additional delivery-owned bootstrap path because a daemon
that is not running cannot serve its own control socket. That path is entered
only after the user clicks the explicit enable button and uses fixed
`systemctl`, `gnome-extensions`, and `gsettings` executables and arguments. The
WebView cannot supply or modify any command input. The frontend method names are:

| Tauri command | Control operation | Required failure behavior |
|---|---|---|
| `control_status` | health snapshot | Return typed unavailable/degraded state |
| `control_get_inventory_consent` | current catalog-disclosure consent | Return server-confirmed `enabled` and scope; never infer from UI state |
| `control_set_inventory_consent` | atomic catalog-disclosure update | Persist and return post-write state; keep prior UI state on any error |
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

## Installed-application catalog consent

The permission screen initially obtains consent with
`get_inventory_consent`. Until that response succeeds the switch is disabled;
an unavailable daemon is shown as an error and never as an off state. Clicking
the switch sends only `{enabled: boolean}` through `set_inventory_consent`.
The UI changes its visible state only from the daemon's successful post-write
response and rejects an inconsistent `enabled`/`scope` pair.

Enabled means the model may receive bounded GIO display names and descriptions
with effective scope `installed_inventory`. Disabled means
`authorized_only`. Neither state grants launch, window discovery,
accessibility read, focus, or action. Revocation is immediate at the daemon
boundary and remains independent from integration onboarding.

## Current limitations

- The browser preview uses a mock adapter and is structural evidence only.
- A GNOME Shell instance that has not discovered the system extension may
  require a new user session; Deskbot never attempts an unsafe Wayland Shell
  restart.
- Signed clean-image acceptance remains release work; fixture package
  reproducibility and isolated dpkg lifecycle tests do not replace it.
