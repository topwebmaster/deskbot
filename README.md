# Deskbot

<p align="center">
  <img src="packaging/desktop/deskbot.svg" alt="Deskbot Logo" width="128" height="128">
</p>

<p align="center">
  <strong>Secure Linux Desktop Automation Plane & Model Context Protocol (MCP) Server for AI Assistants</strong>
</p>

<p align="center">
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-Apache_2.0-blue.svg" alt="License: Apache-2.0"></a>
  <a href=".github/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/mcp-deskbot/deskbot/ci.yml?branch=main" alt="CI Status"></a>
  <a href="https://www.rust-lang.org/"><img src="https://img.shields.io/badge/Rust-1.97%2B-orange.svg" alt="Rust Edition 2024"></a>
  <a href="https://modelcontextprotocol.io/"><img src="https://img.shields.io/badge/MCP-Standard-purple.svg" alt="Model Context Protocol"></a>
  <a href="https://gnome.org"><img src="https://img.shields.io/badge/Platform-Linux%20%2F%20GNOME-green.svg" alt="Linux / GNOME"></a>
</p>

---

## 🌟 Overview

**Deskbot** provides a robust, native, and secure desktop automation boundary for Large Language Models (LLMs) and AI agents running on Linux (GNOME / Wayland / XWayland).

Unlike conventional automation bots that rely on fragile screen-scraping, OCR, or blind coordinate-based mouse/keyboard injection, Deskbot leverages **Linux AT-SPI accessibility semantic trees** and native desktop window management. This allows AI agents to inspect, understand, and interact with desktop applications deterministically—with full awareness of UI widgets, states, labels, and roles.

### 🛡️ Core Security Principles

Deskbot was architected around a strict **fail-closed, least-privilege security model**:
* **Zero Synthetic Mouse/Keyboard Injections**: Interactions execute solely via verified AT-SPI action handles; Deskbot never simulates blind OS-level keystrokes or pointer clicks.
* **Fail-Closed Session Gate**: Automatically locks all automation access when the user's screen is locked (via `systemd-logind` / GNOME Shell). If the workstation is locked, agent requests immediately fail closed and background workers are terminated.
* **Protected Field Redaction**: Passwords, PINs, and sensitive values (e.g. `PASSWORD_TEXT` roles) are never transmitted to LLM context or stored in logs.
* **PID & Window Boundary Enforcement**: Operations are strictly scoped to user-authorized processes and specific window IDs.
* **Audit Trail & Token-Bucket Rate Limiting**: All operations are journaled locally with tamper-evident audit logging and per-client rate limits.

---

## 🏗️ Architecture

```mermaid
graph TD
    subgraph AI["AI Client Plane (Claude / Antigravity / Cursor)"]
        LLM[AI Assistant / MCP Client]
    end

    subgraph Deskbot["Deskbot Desktop Stack"]
        MCP["deskbot-mcp<br/>(Standard I/O JSON-RPC)"]
        Daemon["deskbotd<br/>(Daemon & Security Core)"]
        UI["deskbot-desktop<br/>(Tauri + React Control Panel)"]
        Platform["deskbot-platform-gnome<br/>(GNOME Shell Extension & D-Bus)"]
        ATSPI["deskbot-atspi<br/>(Semantic Accessibility Tree & Workers)"]
    end

    subgraph Desktop["Linux Desktop Environment"]
        Gnome[GNOME Shell / Wayland]
        Apps[Running Applications: Deb / Flatpak / Snap]
        A11y[AT-SPI D-Bus Bus]
    end

    LLM <-->|Model Context Protocol| MCP
    MCP <-->|UNIX Domain Socket| Daemon
    UI <-->|Control Plane Socket| Daemon
    Daemon --> Platform
    Platform <-->|GNOME Shell API| Gnome
    Daemon --> ATSPI
    ATSPI <-->|Semantic A11y Tree| A11y
    A11y <--> Apps
```

### Workspace Crates

| Crate | Purpose |
|---|---|
| [`crates/deskbot-protocol`](crates/deskbot-protocol) | Shared IPC schemas, framing, errors, and public contract data models. |
| [`crates/deskbot-core`](crates/deskbot-core) | Core policy evaluation, bounded window inventories, reference management. |
| [`crates/deskbot-platform`](crates/deskbot-platform) | Abstract SPI traits for window management, session tracking, and app launching. |
| [`crates/deskbot-platform-gnome`](crates/deskbot-platform-gnome) | Native GNOME Shell 46–50 platform integration via D-Bus extension. |
| [`crates/deskbot-platform-fake`](crates/deskbot-platform-fake) | Headless / in-memory test platform for automated testing and CI. |
| [`crates/deskbot-atspi`](crates/deskbot-atspi) | Linux AT-SPI accessibility tree provider, process-isolated workers, and caching. |
| [`crates/deskbotd`](crates/deskbotd) | Main background daemon service enforcing security gates and IPC dispatch. |
| [`crates/deskbot-mcp`](crates/deskbot-mcp) | Model Context Protocol stdio server bridge. |
| [`src-tauri`](src-tauri) / [`ui`](ui) | Desktop settings GUI, tray integration, permissions management, and audit log viewer. |

---

## 🛠️ MCP Tools Reference

Deskbot exposes the standard Model Context Protocol tool suite to connected AI assistants:

| Tool | Description |
|---|---|
| `deskbot_list_applications` | Returns authorized desktop applications (Debian, Flatpak, Snap, AppImage). |
| `deskbot_list_windows` | Returns active top-level windows with stable identifiers and process info. |
| `deskbot_get_state` | Fetches a bounded, privacy-redacted semantic accessibility tree of a window. |
| `deskbot_interact` | Performs a semantic action (click, toggle, type text, select) on an accessible element. |
| `deskbot_focus_app` | Brings an authorized application window to the foreground. |
| `deskbot_launch_app` | Launches an authorized installed desktop application. |
| `deskbot_wait` | Bounded wait for window state changes (e.g. wait for a window to appear or close). |
| `deskbot_capture_window` | Captures a window screenshot for multimodal visual verification. |

---

## 🚀 Quick Start

### Prerequisites

- **Linux Distribution**: Ubuntu 24.04+ (or modern Linux with GNOME 46–50+)
- **Desktop Session**: GNOME on Wayland or X11
- **Accessibility**: AT-SPI enabled (standard on most modern Linux desktop environments)
- **For Building from Source**:
  - Rust 1.85+ (Edition 2024)
  - Node.js 20+ & pnpm
  - Build dependencies: `libgtk-3-dev`, `libwebkit2gtk-4.1-dev`, `libayatana-appindicator3-dev`, `librsvg2-dev`

### Installation

#### Option 1: Debian Package (.deb)

```bash
# Build the reproducible .deb package
sh packaging/build-deb.sh

# Install the package
sudo dpkg -i dist/deskbot_0.1.0_amd64.deb
```

#### Option 2: Building from Source

```bash
# Clone the repository
git clone https://github.com/mcp-deskbot/deskbot.git
cd deskbot

# Build all Rust backend binaries
cargo build --release --workspace

# Build the desktop UI
cd ui
pnpm install
pnpm build
cd ..
```

---

## 🔌 Connecting to AI MCP Clients

Deskbot can be used directly as an MCP server with any MCP-compatible AI client (Claude Desktop, Antigravity, Cursor, LibreChat, Open-WebUI, etc.).

### Claude Desktop Configuration

Add the following to your `claude_desktop_config.json` (located at `~/.config/Claude/claude_desktop_config.json`):

```json
{
  "mcpServers": {
    "deskbot": {
      "command": "deskbot-mcp",
      "args": []
    }
  }
}
```

If running from source without installing system-wide:

```json
{
  "mcpServers": {
    "deskbot": {
      "command": "/path/to/deskbot/target/release/deskbot-mcp",
      "args": []
    }
  }
}
```

---

## 🖥️ Running Deskbot

1. **Start the Background Service**:
   ```bash
   deskbotd
   ```
   Or enable as a systemd user service:
   ```bash
   systemctl --user enable --now deskbot.service
   ```

2. **Open the Settings & Permissions Panel**:
   ```bash
   deskbot-desktop
   ```
   The UI allows you to:
   - View real-time security gate status (daemon connection, session lock state, GNOME extension, AT-SPI accessibility bridge).
   - Toggle installed applications disclosure permissions for AI models.
   - Inspect active client connections and view live security audit journals.

---

## 🧪 Testing and Verification

Deskbot has a comprehensive test suite covering unit tests, security invariant contracts, packaging, documentation traceability, and browser E2E tests:

```bash
# Run all Rust unit and integration tests
cargo test --workspace --exclude deskbot-desktop

# Run UI test suite
cd ui && pnpm test && pnpm build && cd ..

# Check documentation integrity & ADR conformance
sh scripts/check-docs.sh

# Run package static tests
sh tests/package/run-static.sh

# Run GNOME extension contract tests
python3 -m unittest discover -s tests/gnome
```

---

## 📖 Documentation

Complete architectural, security, and developer specifications are available in the [`docs/`](docs/) directory:

- [Documentation Index](docs/index.md)
- [Architecture Overview](docs/architecture/overview.md)
- [Threat Model & Security](docs/security/threat-model.md)
- [MCP Protocol Specification](docs/specifications/mcp-api.md)
- [Platform Porting Guide](docs/platforms/porting-guide.md)
- [Architecture Decision Records (ADRs)](docs/decisions/README.md)

---

## 🤝 Contributing

We welcome contributions! Please see our [Contributing Guide](CONTRIBUTING.md) for details on development setup, architectural invariants, code style, and submitting pull requests.

Please note that this project is released with a [Contributor Code of Conduct](CODE_OF_CONDUCT.md). By participating, you agree to abide by its terms.

---

## 📄 License

Deskbot is open source software licensed under the [Apache License, Version 2.0](LICENSE).
