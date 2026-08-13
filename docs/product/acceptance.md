---
title: Normative acceptance traceability
status: normative
version: 0.1.0
---

# Acceptance traceability

This file is the only normative requirement-to-evidence mapping. A row may not
be marked complete unless its automated test ran on the declared environment.

| Requirement | Contract | Implementation | Test ID | Release evidence | Status |
|---|---|---|---|---|---|
| DB-FUNC-001 | Shell D-Bus v1, Platform SPI | pending GNOME slice | DB-GNOME-001 | `behavior-evidence.md` | planned |
| DB-FUNC-002 | AT-SPI adapter v1 | pending security slice | DB-ATSPI-001 | `behavior-evidence.md` | planned |
| DB-FUNC-003 | MCP interact schema | `SemanticOperation` | DB-ATSPI-010 | `behavior-evidence.md` | in-progress |
| DB-FUNC-004 | MCP API v1 | `deskbot-mcp` | DB-MCP-001 | `behavior-evidence.md` | in-progress |
| DB-FUNC-005 | Launcher contract | pending daemon integration | DB-LAUNCH-001 | `behavior-evidence.md` | planned |
| DB-FUNC-006 | Control IPC v1 | mock UI and Tauri shell | DB-UI-001 | `behavior-evidence.md` | in-progress |
| DB-FUNC-007 | Installed application inventory v1, MCP API v1 | protocol/core/MCP contract implemented; GIO/daemon orchestration pending | DB-APPINV-001 | `behavior-evidence.md` | planned |
| DB-SEC-001 | Error registry v1 | core policy boundary | DB-SEC-001 | `behavior-evidence.md` | planned |
| DB-SEC-002 | Session SPI | `SessionState::permits_model_plane` | DB-SEC-002 | `source-evidence.md` | in-progress |
| DB-SEC-003 | Privacy/redaction | core and AT-SPI protected contracts | DB-SEC-003 | `source-evidence.md` | in-progress |
| DB-SEC-004 | Agent/control IPC v1 | daemon socket skeleton | DB-IPC-010 | `behavior-evidence.md` | in-progress |
| DB-SEC-005 | Audit contract | `deskbot-core::audit` | DB-AUDIT-001 | `source-evidence.md` | in-progress |
| DB-SEC-006 | Binding contract | GNOME binder | DB-BIND-001 | `behavior-evidence.md` | in-progress |
| DB-SEC-007 | Installed application inventory v1, privacy/redaction | protocol/core/MCP boundary implemented; end-to-end sinks pending | DB-APPINV-010 | `behavior-evidence.md` | planned |
| DB-PERF-001 | Snapshot limits | AT-SPI snapshot domain | DB-PERF-001 | `source-evidence.md` | in-progress |
| DB-PERF-002 | Snapshot limits | AT-SPI snapshot domain | DB-PERF-002 | `source-evidence.md` | in-progress |
| DB-PORT-001 | Platform SPI v1 | `deskbot-platform` | DB-PORT-001 | `source-evidence.md` | in-progress |
| DB-PORT-002 | Platform SPI v1 | `deskbot-platform-fake` | DB-PORT-002 | `source-evidence.md` | in-progress |
| DB-PACK-001 | Debian layout | pending delivery slice | DB-PACK-001 | `package-evidence.md` | planned |
| DB-PACK-002 | Debian lifecycle | maintainer scripts | DB-PACK-002 | `package-evidence.md` | in-progress |
