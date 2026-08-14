# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.1.0] - 2026-08-14

### Added
- **Core Architecture & Security**:
  - Fail-closed security gate integrating `systemd-logind` and GNOME session lock states.
  - Process-isolated worker architecture for Linux AT-SPI accessibility tree inspection.
  - Bounded semantic snapshots with automatic redaction of `PASSWORD_TEXT` and protected fields.
  - Tamper-evident local audit journal with automatic log rotation.
  - Token-bucket per-peer rate limiting and connection tracking.
- **Model Context Protocol (MCP) Server**:
  - Additive v1 MCP tool registry via `deskbot-mcp` (`deskbot_list_applications`, `deskbot_list_windows`, `deskbot_get_state`, `deskbot_interact`, `deskbot_focus_app`, `deskbot_launch_app`, `deskbot_wait`, `deskbot_capture_window`).
  - Stdio JSON-RPC transport for Claude Desktop, Antigravity, and other MCP clients.
- **Platform Integrations**:
  - GNOME Shell 46–50 platform integration extension over D-Bus (`dev.deskbot.Shell1`).
  - Native GIO application enumeration supporting Debian (.deb), Flatpak, Snap, AppImage, and Wine apps.
  - Wayland and XWayland window tracking and authoritative focus verification.
- **Desktop Control Panel**:
  - Tauri + React desktop UI with system tray indicator (`deskbot-desktop`).
  - 5-component trust chain status screen.
  - Opt-in installed application disclosure toggle.
  - Active client connection viewer and audit log explorer.
  - Multi-language support (RU and EN).
- **Packaging & Delivery**:
  - Reproducible Debian `.deb` package builder (`packaging/build-deb.sh`).
  - Opt-in `systemd` user service unit with security hardening.
  - Man pages for `deskbotd` and `deskbot-control`.
- **Documentation & Testing**:
  - Full specifications, architecture decision records (ADR 0001–0013), and threat models in `docs/`.
  - Comprehensive unit, integration, conformance, and security contract test suites.
