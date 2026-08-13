---
id: ADR-0005
status: accepted
date: 2026-08-13
---
# Snapshot, reference, and epoch lifecycle

Opaque references bind daemon, provider, session, policy, window lifetime,
snapshot generation, node identity, and advertised operation. A change to any
component invalidates the reference before dispatch.

