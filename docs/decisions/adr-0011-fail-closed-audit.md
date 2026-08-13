---
id: ADR-0011
status: accepted
date: 2026-08-13
---
# Fail-closed audit

A side effect is dispatched only after its redacted audit intent is durably
accepted. Unavailable audit storage yields `AUDIT_UNAVAILABLE` without action.

