---
title: Normative acceptance traceability
status: normative
version: 0.1.0
---

# Acceptance traceability

This file is the only normative requirement-to-evidence mapping. `verified`
means the named automated or live test ran at the tier described in the linked
evidence. `partial` means implementation exists but a required environment or
negative/live gate is missing. No source-only or development-host result is a
substitute for clean-image release acceptance.

Release evidence links below are relative to
[`docs/releases/0.1.0`](../releases/0.1.0/).

| Requirement | Contract | Implementation | Test ID | Release evidence | Status |
|---|---|---|---|---|---|
| DB-FUNC-001 | Shell D-Bus v1, Platform SPI | `extension`, `deskbot-platform-gnome`, `window_inventory` | DB-GNOME-001 | [behavior](../releases/0.1.0/behavior-evidence.md), [GNOME live](../platforms/gnome-50/live-evidence-2026-08-14.md) | verified |
| DB-FUNC-002 | AT-SPI adapter v1, accessibility model | `deskbot-atspi`, `deskbotd::accessibility` | DB-ATSPI-001 | [behavior](../releases/0.1.0/behavior-evidence.md) | verified |
| DB-FUNC-003 | MCP interact schema, semantic-only ADR | `SemanticOperation`, operation-bound refs, isolated worker | DB-ATSPI-010 | [behavior](../releases/0.1.0/behavior-evidence.md) | verified |
| DB-FUNC-004 | MCP API v1 | `deskbot-mcp`, `deskbotd` | DB-MCP-001 | [installed](../releases/0.1.0/installed-evidence.md) | verified |
| DB-FUNC-005 | GIO-only launch contract | `application_catalog::launch`, daemon idempotency/launch coordinator | DB-LAUNCH-001 | [installed](../releases/0.1.0/installed-evidence.md), [behavior](../releases/0.1.0/behavior-evidence.md) | verified on the final executable payload installed on the development host |
| DB-FUNC-006 | Control IPC v1 | Tauri control client and React status/permissions/connections/logs | DB-UI-001 | [behavior](../releases/0.1.0/behavior-evidence.md) | verified on development host |
| DB-FUNC-007 | Installed application inventory v1 | GIO catalog, daemon policy projection, MCP tool | DB-APPINV-001 | [installed](../releases/0.1.0/installed-evidence.md) | verified on development host |
| DB-FUNC-008 | MCP wait and Agent IPC cancellation | `WaitCondition`, bounded waiter, cancellation registry | DB-WAIT-001 | [source](../releases/0.1.0/source-evidence.md), [behavior](../releases/0.1.0/behavior-evidence.md) | verified at source and development-host tiers |
| DB-FUNC-009 | Control IPC/configuration v1 | persistent consent control methods and UI toggle | DB-CONSENT-001 | [installed](../releases/0.1.0/installed-evidence.md) | verified through installed off/on/restore control sequence |
| DB-SEC-001 | Error registry v1 | policy-filtered model plane | DB-SEC-001 | [behavior](../releases/0.1.0/behavior-evidence.md) | verified for listed/stale targets; full oracle matrix source-tested |
| DB-SEC-002 | Session SPI and fail-closed lock ADR | two-source GNOME ScreenShield/logind observer | DB-SEC-002 | [source](../releases/0.1.0/source-evidence.md) | partial: unattended real-lock gate intentionally not run |
| DB-SEC-003 | Privacy/redaction contract | protected-node no-read and sensitive payload wrappers | DB-SEC-003 | [installed](../releases/0.1.0/installed-evidence.md), [source](../releases/0.1.0/source-evidence.md) | verified at source and role-detection tiers |
| DB-SEC-004 | Agent/control IPC v1 | effective-UID peer check and `0600` sockets | DB-IPC-010 | [installed](../releases/0.1.0/installed-evidence.md) | verified on development host |
| DB-SEC-005 | Fail-closed audit ADR | intent/outcome JSONL, no-follow open, bounded rotation | DB-AUDIT-001 | [behavior](../releases/0.1.0/behavior-evidence.md), [source](../releases/0.1.0/source-evidence.md) | verified |
| DB-SEC-006 | Window/accessibility binding contract | GNOME authoritative and unique verified-fallback binder | DB-BIND-001, DB-XWAYLAND-001 | [GNOME live](../platforms/gnome-50/live-evidence-2026-08-14.md), [behavior](../releases/0.1.0/behavior-evidence.md) | native Wayland and XWayland verified fallback passed; authoritative hint path remains source-only |
| DB-SEC-007 | Installed application inventory/privacy | bounded safe-field projection and model-selected-scope rejection | DB-APPINV-010 | [installed](../releases/0.1.0/installed-evidence.md), [source](../releases/0.1.0/source-evidence.md) | verified |
| DB-SEC-008 | Killable AT-SPI worker contract | process semantic/snapshot runners and per-app circuit | DB-WORKER-001 | [source](../releases/0.1.0/source-evidence.md) | verified at source tier |
| DB-SEC-009 | Accessibility cache lifecycle | cache dirty-set/listener/snapshot reconciliation | DB-CACHE-001 | [source](../releases/0.1.0/source-evidence.md) | verified at source tier |
| DB-SEC-010 | Agent IPC v1 | bounded framing, peer/runtime validation and timeouts | DB-IPC-020 | [source](../releases/0.1.0/source-evidence.md) | verified at source tier; cross-user live process not run |
| DB-SEC-011 | Agent IPC/MCP runtime | peer-PID token buckets, cancellation, operation IDs | DB-RUNTIME-001 | [source](../releases/0.1.0/source-evidence.md) | verified at source tier |
| DB-PERF-001 | Accessibility snapshot limits | hot/cold worker deadlines | DB-PERF-001 | [source](../releases/0.1.0/source-evidence.md) | partial: target-host latency distribution not measured |
| DB-PERF-002 | Accessibility snapshot limits | bounded traversal and serialization | DB-PERF-002 | [source](../releases/0.1.0/source-evidence.md) | verified at source tier |
| DB-PERF-003 | Agent IPC runtime limits | token buckets, peer/global wait permits, frame/idempotency bounds | DB-RUNTIME-001 | [source](../releases/0.1.0/source-evidence.md) | verified at source tier |
| DB-PORT-001 | Platform SPI v1 | protocol/core/platform crates have no GNOME imports | DB-PORT-001 | [source](../releases/0.1.0/source-evidence.md) | verified at source tier |
| DB-PORT-002 | Platform SPI v1 | `deskbot-platform-fake` | DB-PORT-002 | [source](../releases/0.1.0/source-evidence.md) | verified at source tier |
| DB-PACK-001 | Debian package layout | package assembler and real release binaries | DB-PACK-001 | [package](../releases/0.1.0/package-evidence.md), [installed](../releases/0.1.0/installed-evidence.md) | partial: lintian and development-host install passed; clean GNOME image pending |
| DB-PACK-002 | Debian lifecycle | inert maintainer scripts | DB-PACK-002 | [package](../releases/0.1.0/package-evidence.md) | verified |
| DB-PACK-003 | Debian lifecycle/reproducibility | isolated dpkg-root harness and normalized package timestamps | DB-PACK-LIFECYCLE-001, DB-PACK-REPRO-001 | [package](../releases/0.1.0/package-evidence.md) | verified in isolated root/fixture tier, not a clean GNOME VM |
