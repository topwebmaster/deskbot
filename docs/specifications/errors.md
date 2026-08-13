---
title: Error registry v1
status: normative
version: 1
---

# Error registry

Model-plane errors are serialized in a result envelope with `code`, `message`,
`retryable`, and optional retry/operation metadata. `BLOCKED` is deliberately
absent. Unknown and unauthorized targets both map to `TARGET_UNAVAILABLE`.

Stable codes: `TARGET_UNAVAILABLE`, `CONFIG_INVALID`, `A11Y_DISABLED`,
`PLATFORM_UNAVAILABLE`, `SESSION_LOCKED`, `UNSUPPORTED_IDENTITY`,
`A11Y_MAPPING_AMBIGUOUS`, `UNSUPPORTED_ACCESSIBILITY`, `UNSUPPORTED_ACTION`,
`STALE_SNAPSHOT`, `FOCUS_DENIED`, `AMBIGUOUS_TARGET`, `RATE_LIMITED`,
`DEADLINE_EXCEEDED`, `OUTCOME_UNKNOWN`, `CIRCUIT_OPEN`, `AUDIT_UNAVAILABLE`, and
`INTERNAL_ERROR`.

Removing or changing code semantics requires a versioned RFC. Messages are
diagnostic, non-normative, and must contain no title, identity evidence,
protected value, native handle, or policy match detail.

Audit intent failure happens before dispatch and maps to `AUDIT_UNAVAILABLE`.
Audit outcome failure happens after dispatch and maps to `OUTCOME_UNKNOWN` with
the existing operation ID; it never implies that no side effect occurred.

`UNSUPPORTED_IDENTITY` may be returned only by control-plane validation before a
target is addressed (for example, while saving an allowlist rule). For any
model-plane request that names or implies a target, missing, blocked, weakly
identified, revoked, and unknown targets all return `TARGET_UNAVAILABLE` with
indistinguishable fields. This prevents target-existence and policy oracles.
