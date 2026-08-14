# Security Policy

## Reporting Security Vulnerabilities

The Botwarden team takes security vulnerabilities seriously. If you believe you have found a security issue in Botwarden, please **do not report it through a public GitHub issue**.

Instead, please report security issues through one of the following private channels:
- Send an encrypted or secure email to the security maintainers: `security@botwarden.dev` (or open a private GitHub Security Advisory).
- Provide a detailed description of the vulnerability, reproduction steps, affected versions, and potential impact.

We will acknowledge receipt of your report within 48 hours and work with you to remediate and publish a CVE / advisory in a coordinated disclosure.

## Security Architecture & Invariants

Botwarden is built from the ground up on the principle of **least privilege, fail-closed design, and strong process isolation**:

1. **No Synthetic Raw Keystrokes or Clicks**:
   Botwarden never generates synthetic low-level X11/Wayland input events. All interactions occur via verified Linux AT-SPI accessibility semantic tree actions.
2. **Fail-Closed Session Gate**:
   When the desktop session is locked (via systemd-logind or GNOME Shell lock screen), all agent operations immediately fail closed, in-flight background worker processes are terminated, and cached states are purged.
3. **Protected Data & Password Redaction**:
   Sensitive UI elements (such as `PASSWORD_TEXT` roles and protected inputs) are never exposed to LLM context or written to audit logs.
4. **PID and Window Boundary Scoping**:
   Deskbot bounds all discovery and actions to authorized application process IDs and window IDs. Cross-application or ambiguous window targets are rejected.
5. **Auditing & Rate Limiting**:
   All operations are tracked in local, tamper-evident audit journals with strict per-peer token bucket rate limits.
6. **No Native Handles Outside Platform Boundary**:
   Native window handles, D-Bus bus addresses, and private object paths are strictly preserved inside platform adapters and never leaked over the wire.

For complete details on the security model, threat analysis, and review checklists, see:
- [Threat Model](docs/security/threat-model.md)
- [Authorization Architecture](docs/security/authorization.md)
- [Privacy and Redaction](docs/security/privacy-and-redaction.md)
- [Secure Development Guide](docs/security/secure-development.md)
- [Security Review Checklist](docs/security/review-checklist.md)
