# Installed evidence

Status: development-host installation verified on Ubuntu 26.04 amd64 and GNOME
Shell 50.1 on 2026-08-13. Clean-image acceptance remains pending.

- PolicyKit/apt installed `deskbot 0.1.0 amd64` and `dpkg-query` reports
  `install ok installed`.
- `/usr/bin/deskbot`, `/usr/bin/deskbot-mcp`, `/usr/libexec/deskbotd`, the
  GNOME extension, desktop entry, documentation, and user unit are installed.
- Maintainer scripts did not enable the service, extension, or accessibility.
- Explicit user consent then enabled toolkit accessibility and the user service.
- Initial service startup exposed an Ubuntu user-manager incompatibility:
  `ProtectClock`, `ProtectKernelLogs`, and `ProtectKernelModules` each caused
  `218/CAPABILITIES`. Each directive was isolated with `systemd-run --user`;
  the remaining restrictions passed. The three incompatible directives were
  removed from the package unit after explicit user approval.
- The final `deskbotd.service` is enabled and active. Both agent and control
  sockets exist under `/run/user/1000` with mode `0600` and owner `ram`.
- The installed MCP binary completed `initialize`, exposed seven tools, kept
  stderr empty, and reached the daemon through its socket.
- Before the observer was implemented, the installed daemon returned the
  expected fail-closed `SESSION_LOCKED`; no guard was bypassed. The rebuilt
  package was then installed with administrator authorization. The installed
  `/usr/libexec/deskbotd` hash matches the release binary, and the user service
  runs that installed path without an executable override.
- The final installed `/usr/bin/deskbot-mcp` completed `initialize`, advertised
  all seven tools, and called `deskbot_list_applications` through the installed
  daemon. The result was `ok=true`, `scope=installed_inventory`,
  `complete=true`, with 167 entries and no keys outside `name`, `generic_name`,
  `description`, and `launch_alias`.
- Explicit control-plane consent for full application-name inventory is stored
  in a per-user systemd drop-in. It does not change the package default and
  cannot be elevated through MCP arguments.
- Codex globally registers `deskbot` as stdio `/usr/bin/deskbot-mcp`; the
  `deskbot-mcp-control` skill is installed and validates under
  `/home/ram/.agents/skills`.

- The rebuilt panel launched as the installed `/usr/bin/deskbot`, created one
  focused `Deskbot — Settings` window, and a second launch reused that process.
  The control request used by the panel returned `ok=true` with `ready` for
  daemon, GNOME extension, accessibility, session and MCP. Agent and control
  sockets were owned by the current user with mode `0600`.
- Installed and release hashes matched for `/usr/bin/deskbot`,
  `/usr/bin/deskbot-mcp`, and `/usr/libexec/deskbotd` before the final CSS-only
  panel rebuild; the final package was then reinstalled.

After a normal user-session restart, GNOME Shell 50.1 discovered the system
extension. `gnome-extensions info deskbot@deskbot` reports `Enabled: Yes` and
`State: ACTIVE`; the private Shell D-Bus snapshot and focus activation were
verified. A module already loaded by Shell may retain its previous JavaScript
code across disable/enable; the package contains the corrected source and no
unsafe Wayland Shell restart was attempted.
