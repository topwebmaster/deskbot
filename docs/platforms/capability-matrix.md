---
title: Platform capability matrix
status: generated-projection
version: 1
source: platform-capabilities.toml
---

# Capability matrix

[`platform-capabilities.toml`](platform-capabilities.toml) is the only normative
source. This checked-in Markdown projection is reviewed for equality by the
documentation gate; status applies only to Ubuntu 26.04 amd64, GNOME Shell
50.1, and the concrete fixture/environment in the limitation column.

| Capability | Status | Quality | Mechanism | Limitation | Evidence |
|---|---|---|---|---|---|
| `windows.enumerate` | supported | authoritative | Shell `GetSnapshot` | eligible normal/dialog/modal windows only | DB-GNOME-001 |
| `windows.events` | supported | authoritative | invalidation signals plus full reconciliation | signal counts/order are not authoritative | DB-GNOME-001 |
| `windows.minimized` | supported | authoritative | Mutter state | live XWayland fixture | DB-GNOME-001 |
| `windows.workspace` | supported | authoritative | Mutter workspace index | unknown stays null | DB-GNOME-001 |
| `windows.activate` | supported | authoritative | `Main.activateWindow` | may be denied | DB-GNOME-001 |
| `windows.focus_verify` | supported | authoritative | observed focus equality | one-second confirmation | DB-GNOME-001 |
| `windows.backend_classification` | supported | authoritative | Mutter client type | does not imply accessibility | DB-GNOME-001 |
| `windows.xwayland` | partial | verified_fallback | X11 classification plus PID/title AT-SPI binding | GTK Calculator fixture only | DB-XWAYLAND-001 |
| `identity.process` | supported | authoritative | PID plus `/proc` executable/UID/start time | PID alone never authorizes | DB-XWAYLAND-001 |
| `identity.sandbox` | partial | authoritative | sandbox ID/cgroup/Snap/Flatpak evidence | Firefox tree unavailable | DB-SNAP-001 |
| `a11y.bind_authoritative` | experimental | authoritative | exact Mutter AT-SPI hint pair | no live complete-pair fixture | DB-BIND-001 |
| `a11y.bind_verified_fallback` | supported | verified_fallback | unique same PID plus exact title | GTK Calculator fixtures only | DB-XWAYLAND-001 |
| `applications.snap-firefox-a11y` | unsupported | unavailable | AT-SPI `GetChildren` denied | no synthetic fallback | DB-SNAP-001 |
| `session.lock_observe` | experimental | authoritative | ScreenShield plus logind | no unattended real-lock gate | DB-SEC-002 |
| `launcher.xdg` | supported | authoritative | GIO desktop-entry launch | acceptance is not readiness; window is observed separately | DB-LAUNCH-001 |
| `launcher.activation_token` | unsupported | unavailable | not implemented | GIO acceptance is not focus/readiness | DB-LAUNCH-001 |
| `service.systemd_user` | supported | authoritative | explicit user-unit enablement | package never auto-enables | DB-PACK-002 |
| `service.xdg_autostart` | unsupported | unavailable | not shipped | systemd user service only | DB-PACK-001 |
| `integration.enable_programmatically` | partial | authoritative | fixed Tauri adapter commands | new Shell discovery may need new session | DB-UI-001 |
| `tray.appindicator` | partial | authoritative | Tauri/libappindicator | clean-image visual gate pending | DB-UI-001 |
| `tray.status_notifier` | experimental | verified_fallback | Tauri/AppIndicator bridge | no direct conformance evidence | DB-UI-001 |
| `package.deb` | partial | authoritative | deterministic `dpkg-deb` assembly | lintian/development-host passed; clean GNOME VM pending | DB-PACK-001 |

No row represents “Wayland in general”, GNOME versions other than 50, arbitrary
X11 applications, arbitrary Snap applications, or a second production backend.
