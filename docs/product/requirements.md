---
title: Deskbot v0.1 requirements
status: normative
version: 0.1.0
---

# Requirements

| ID | Requirement | Owner | Required evidence |
|---|---|---|---|
| DB-FUNC-001 | Enumerate and focus GNOME 50 windows using a versioned adapter. | GNOME | DB-GNOME-001 |
| DB-FUNC-002 | Produce bounded AT-SPI snapshots only after authorized binding. | Security | DB-ATSPI-001 |
| DB-FUNC-003 | Perform only published semantic invoke, text, clear, and select operations. | Security | DB-ATSPI-010 |
| DB-FUNC-004 | Expose the versioned Deskbot MCP tool set over stdio and tolerate additive tool discovery within v1. | Root | DB-MCP-001 |
| DB-FUNC-005 | Launch only allowlisted desktop IDs through GIO. | Root | DB-LAUNCH-001 |
| DB-FUNC-006 | Provide status, permissions, connections, and logs in RU/EN UI. | Delivery | DB-UI-001 |
| DB-FUNC-007 | Give the model a bounded application catalog: policy-authorized entries by default and the user-visible GIO/XDG installed inventory only after explicit consent. | Root | DB-APPINV-001 |
| DB-FUNC-008 | Wait for one exact authorized-window condition for at most 30 seconds, with deadline, policy/session invalidation, cancellation, and bounded concurrency. | Root | DB-WAIT-001 |
| DB-FUNC-009 | Expose persistent explicit installed-inventory consent only through the control plane; changing it invalidates model-plane authority before acknowledgement. | Root/Delivery | DB-CONSENT-001 |
| DB-SEC-001 | Blocked and unknown model-plane targets are indistinguishable. | Root | DB-SEC-001 |
| DB-SEC-002 | Only `unlocked` session state permits model-plane work. | Security | DB-SEC-002 |
| DB-SEC-003 | Protected values never enter outputs, logs, cache, or evidence. | Security | DB-SEC-003 |
| DB-SEC-004 | Agent and control Unix sockets are `0600` and validate `SO_PEERCRED`. | Root | DB-IPC-010 |
| DB-SEC-005 | Audit failure prevents side effects. | Security | DB-AUDIT-001 |
| DB-SEC-006 | Any identity or accessibility ambiguity fails without action. | Security | DB-BIND-006 |
| DB-SEC-007 | Application catalog never exposes desktop IDs, categories, icons, commands, paths, argv, URI handlers, environment, actions, hidden entries, or implicit launch authority. | Root | DB-APPINV-010 |
| DB-SEC-008 | Accessibility traversal and actions execute in bounded, killable per-application workers; one failing application cannot disable another. | Security | DB-WORKER-001 |
| DB-SEC-009 | Cache gaps, listener loss, event overflow and snapshot races invalidate incremental accessibility state rather than returning stale certainty. | Security | DB-CACHE-001 |
| DB-SEC-010 | IPC rejects malformed, oversized, partial, slow, expired, wrong-version and wrong-UID clients before unauthorized dispatch. | Root | DB-IPC-020 |
| DB-SEC-011 | Read, side-effect and launch requests are rate-limited per peer process; cancellation and post-dispatch uncertainty never claim a side effect did not occur. | Root | DB-RUNTIME-001 |
| DB-PERF-001 | Hot snapshots target 80 ms; cold snapshots target 300 ms. | Security | DB-PERF-001 |
| DB-PERF-002 | Snapshots are bounded to depth 20, 1000 nodes, and 256 KiB. | Security | DB-PERF-002 |
| DB-PERF-003 | Enforce read 20/s burst 40, side effects 5/s burst 10, launch 2/min, 16 waits per connector, 64 global waits, 1 MiB frames and bounded idempotency retention. | Root | DB-RUNTIME-001 |
| DB-PORT-001 | MCP, policy, refs, and UI domain types contain no GNOME dependencies. | Root | DB-PORT-001 |
| DB-PORT-002 | A second fake adapter compiles and passes platform conformance unchanged. | Root | DB-PORT-002 |
| DB-PACK-001 | Build `deskbot_0.1.0_amd64.deb` with the declared package layout. | Delivery | DB-PACK-001 |
| DB-PACK-002 | Package lifecycle never enables user service or extension silently. | Delivery | DB-PACK-002 |
| DB-PACK-003 | Install, upgrade, remove and reinstall preserve per-user config/audit, and identical fixture inputs reproduce a byte-identical package. | Delivery | DB-PACK-LIFECYCLE-001, DB-PACK-REPRO-001 |

Scope is Ubuntu 26.04 amd64, GNOME 50, Wayland. The deterministic GTK
Calculator XWayland path is a fixture-scoped partial capability; it is not a
claim that arbitrary X11 applications are controllable. Snap Firefox remains
unsupported for accessibility after its same-PID AT-SPI application denied
tree enumeration. Screenshots, OCR, network MCP, synthetic input, arbitrary
argv, and remote WebView content are excluded.
