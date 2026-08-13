---
id: ADR-0006
status: accepted
date: 2026-08-13
---
# Fail-closed session lock

Only confirmed `unlocked` permits model-plane. Locked, transitioning, unknown,
or lost observation cancel work, clear accessibility state, and increment the
session epoch.

