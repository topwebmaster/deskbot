# Installed evidence

Status: the final executable payload is installed and verified on the Ubuntu
26.04 amd64 development host with GNOME Shell 50.1 on 2026-08-14. The final
`.deb` differs only in closeout documentation; its PolicyKit-mediated reinstall
timed out before `dpkg` started. Clean-image acceptance remains pending.

Installed artifact:

```text
deskbot 0.1.0 amd64 — install ok installed
package digest: recorded in the external .deb.sha256 sidecar
dpkg -V deskbot: clean
```

- `/usr/bin/deskbot`, `/usr/bin/deskbot-mcp`, `/usr/libexec/deskbotd`,
  `/usr/libexec/deskbot-atspi-worker`, the GNOME extension, desktop entry,
  icons, current documentation and user unit are installed.
- The installed four executable hashes match the package hashes recorded in
  [package evidence](package-evidence.md).
- `deskbotd.service` is active; toolkit accessibility is true; GNOME reports
  `deskbot@deskbot` enabled and `ACTIVE`.
- Agent and control sockets are owned by the current user with mode `0600`.
  The isolated worker is executable with mode `0755`.
- The tested Ubuntu user manager rejects `ProtectClock`,
  `ProtectKernelLogs`, and `ProtectKernelModules` for this user service with
  `218/CAPABILITIES`; the package omits those three directives and retains the
  independently passing hardening controls.

The installed control plane completed the inventory-consent sequence
off → on → restored to the user's prior value. Every response confirmed the
effective scope, persistence was immediate, and MCP could not supply or widen
the scope. The final panel exposes this control through its typed explicit
switch; package installation itself still does not grant broad inventory.

The installed MCP smoke passed through `/usr/bin/deskbot-mcp`:

- MCP `initialize` and `tools/list` returned protocol `2025-06-18` and seven
  tools with protocol-only stdout;
- `deskbot_list_applications` returned `installed_inventory`, `complete=true`
  and 167 safe application entries;
- `deskbot_launch_app` accepted the allowlisted Calculator alias through GIO;
- one authorized Calculator window appeared, focus was verified,
  `deskbot_wait` matched actual focus, and `deskbot_get_state` returned a
  truthful bounded partial snapshot at the default depth; the separate strict
  semantic-action gate obtained a complete depth-20 snapshot;
- the harness refused to reuse a pre-existing Calculator and terminated only
  its exact executable/PID fixture.

The installed settings application launched from `/usr/bin/deskbot`; one
`Deskbot — Settings` window was found for PID 1073600. All five health
components were `ready`. A second launch retained one settings PID/window,
proving the installed single-instance recovery path rather than creating a
second blank panel.

Codex registers the MCP server as stdio `/usr/bin/deskbot-mcp`; the
`deskbot-mcp-control` skill is installed under `/home/ram/.agents/skills`.

Orca 50.2 with AT-SPI2 2.60.4 independently identified
`PASSWORD_TEXT=40` and `PANEL=39`; this role evidence guards against reading
protected values or over-redacting ordinary panels.

The installed source file and extension owner boundary are verified, but the
currently running GNOME Shell may retain an earlier GJS module after
disable/enable. A fresh Shell/session started after this final package is still
required to prove evaluation of the packaged JavaScript. No unsafe in-place
Wayland Shell restart was attempted.
