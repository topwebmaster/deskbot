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
- A real installed `deskbot_list_applications` request returned the expected
  fail-closed `SESSION_LOCKED`, because production session-state observation is
  not connected yet. No attempt was made to bypass that guard.
- Codex globally registers `deskbot` as stdio `/usr/bin/deskbot-mcp`; the
  `deskbot-mcp-control` skill is installed and validates under
  `/home/ram/.agents/skills`.

The GNOME extension files are present in the system extension directory, but
the already-running Shell session has not discovered the newly installed
extension. Enabling it requires a refreshed GNOME session and is not claimed.
