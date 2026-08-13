---
title: Deskbot documentation
status: normative
version: 0.1.0
---

# Deskbot documentation

This is the single entry point for product, implementation, porting, security,
testing, operations, and release documentation.

- [Product requirements](product/requirements.md) and [acceptance traceability](product/acceptance.md)
- [Architecture overview](architecture/overview.md), [boundaries](architecture/boundaries.md), [session-state gate](architecture/session-state-gate.md), [platform SPI](architecture/platform-adapter.md), and [window/accessibility binding](architecture/window-a11y-binding.md)
- [MCP API](specifications/mcp-api.md), [installed application inventory](specifications/installed-applications.md), [MCP tool schema](specifications/schemas/mcp-tools.schema.json), [IPC](specifications/agent-ipc.md), [errors](specifications/errors.md), and [configuration](specifications/configuration.md)
- [Threat model](security/threat-model.md), [authorization](security/authorization.md), and [privacy](security/privacy-and-redaction.md)
- [Porting guide](platforms/porting-guide.md), [backend template](platforms/backend-template.md), and [capability matrix](platforms/capability-matrix.md)
- [Architecture decisions](decisions/README.md)
- [Test strategy](testing/strategy.md) and [release gates](testing/release-gates.md)
- [Development environment](operations/development-environment.md) and [installation](operations/installation.md)
- [Debian packaging](packaging/debian.md)
- v0.1.0 evidence: [source](releases/0.1.0/source-evidence.md), [package](releases/0.1.0/package-evidence.md), [installed](releases/0.1.0/installed-evidence.md), [behavior](releases/0.1.0/behavior-evidence.md), and [known limitations](releases/0.1.0/known-limitations.md)

Normative precedence is: machine-readable schema, normative specification,
accepted ADR/RFC, implementation, then explanatory documentation. A mismatch is
a release blocker rather than permission to guess intent.
