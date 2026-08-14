---
title: Deskbot documentation
status: normative
version: 0.1.0
---

# Deskbot documentation

This is the single entry point for product, implementation, porting, security,
testing, operations, and release documentation.

- Product: [requirements](product/requirements.md), [v0.1 scope](product/scope-v1.md), and [normative acceptance traceability](product/acceptance.md).
- Architecture: [overview](architecture/overview.md), [boundaries](architecture/boundaries.md), [portable core](architecture/portable-core.md), [session-state gate](architecture/session-state-gate.md), [platform SPI](architecture/platform-adapter.md), and [window/accessibility binding](architecture/window-a11y-binding.md).
- Specifications: [MCP API](specifications/mcp-api.md), [installed application inventory](specifications/installed-applications.md), [MCP tool schema](specifications/schemas/mcp-tools.schema.json), [agent IPC](specifications/agent-ipc.md), [control IPC](specifications/control-ipc.md), [errors](specifications/errors.md), and [configuration](specifications/configuration.md).
- Security: [threat model](security/threat-model.md), [authorization](security/authorization.md), [privacy/redaction](security/privacy-and-redaction.md), [secure development](security/secure-development.md), and [review checklist](security/review-checklist.md).
- Platforms: [porting guide](platforms/porting-guide.md), [backend template](platforms/backend-template.md), [capability matrix](platforms/capability-matrix.md), [normative TOML manifest](platforms/platform-capabilities.toml), [GNOME 50 adapter](platforms/gnome-50/README.md), [GNOME limitations](platforms/gnome-50/limitations.md), and [dated GNOME live evidence](platforms/gnome-50/live-evidence-2026-08-14.md).
- Delivery: [control panel](delivery/control-panel.md), [UI porting](delivery/platform-ui-porting.md), [Debian packaging](packaging/debian.md), [installation](operations/installation.md), and [development environment](operations/development-environment.md).
- Governance/testing: [glossary](glossary.md), [architecture decisions](decisions/README.md), [test strategy](testing/strategy.md), [conformance registry](testing/conformance-suite.md), and [release gates](testing/release-gates.md).
- v0.1.0 evidence: [index](releases/0.1.0/README.md), [source](releases/0.1.0/source-evidence.md), [package](releases/0.1.0/package-evidence.md), [installed](releases/0.1.0/installed-evidence.md), [behavior](releases/0.1.0/behavior-evidence.md), and [known limitations](releases/0.1.0/known-limitations.md)

Normative precedence is: machine-readable schema, normative specification,
accepted ADR/RFC, implementation, then explanatory documentation. A mismatch is
a release blocker rather than permission to guess intent.
