---
title: Error registry v1
status: normative
version: 1
---

# Error registry

Model-plane errors are serialized in a result envelope with `code`, `message`,
`retryable`, and optional retry/operation metadata. `BLOCKED` is deliberately
absent. Unknown and unauthorized targets both map to `TARGET_UNAVAILABLE`.

| Code | Meaning and safe client response | Retry metadata |
|---|---|---|
| `TARGET_UNAVAILABLE` | Named/implied target is missing, blocked, revoked, weakly identified, or otherwise unavailable. Do not probe for which case. | normally no |
| `CONFIG_INVALID` | Complete authorization config is absent from model-plane because parsing, metadata, validation, or persistence failed. Repair through local control/operations. | no until repaired |
| `A11Y_DISABLED` | Toolkit accessibility is disabled. Only explicit local enablement may change it. | after operator action |
| `PLATFORM_UNAVAILABLE` | Required GNOME, GIO, AT-SPI, IPC, or provider state could not be obtained. | normally yes |
| `SESSION_LOCKED` | Session is locked, transitioning, or cannot be confirmed unlocked. | current runtime emits `retryable=false`; a later new request after unlock is allowed |
| `UNSUPPORTED_IDENTITY` | Control-plane rule cannot establish supported strong identity. Never use this to describe a model target. | no |
| `A11Y_MAPPING_AMBIGUOUS` | Authorized window maps to multiple equally valid accessibility targets. | no action; retry only after target topology changes |
| `UNSUPPORTED_ACCESSIBILITY` | Authorized application does not expose a supported semantic tree/binding. | no synthetic fallback |
| `UNSUPPORTED_ACTION` | Ref/operation is not an exact currently advertised provider semantic operation. | no |
| `STALE_SNAPSHOT` | Any ref epoch/generation component changed. Guaranteed no dispatch for that stale request. | take a new snapshot |
| `FOCUS_DENIED` | Platform accepted focus request but actual focus was not confirmed. | context-dependent |
| `AMBIGUOUS_TARGET` | More than one authorized rule/window candidate satisfies a request. No candidate is selected. | no until ambiguity changes |
| `RATE_LIMITED` | Authenticated peer exceeded its class bucket or bounded capacity. | yes; `retry_after_ms` present |
| `DEADLINE_EXCEEDED` | Deadline elapsed before dispatch, wait timed out, or a cancellable read/wait stopped. | context-dependent; message distinguishes guaranteed pre-dispatch |
| `OUTCOME_UNKNOWN` | Side effect was dispatched but confirmation or durable outcome recording failed. Never retry with a new idempotency key blindly. | `operation_id` present |
| `CIRCUIT_OPEN` | One application's accessibility worker circuit is temporarily open after repeated failures. | yes after breaker interval |
| `AUDIT_UNAVAILABLE` | Required intent or outcome could not be persisted/read. Intent failure prevents dispatch. | no until storage repaired |
| `INTERNAL_ERROR` | Contract encoding, impossible state, idempotency misuse, or unexpected internal failure. It grants no fallback. | context-dependent |

Removing or changing code semantics requires a versioned RFC. Messages are
diagnostic, non-normative, and must contain no title, identity evidence,
protected value, native handle, or policy match detail.

Envelope invariants:

- success has `ok=true`, `data`, and no `error`;
- failure has `ok=false`, `error`, and no partial `data`;
- `retry_after_ms` appears only when a bounded retry delay is known;
- `operation_id` appears when a side-effect attempt must be reconciled;
- error text is safe to show in the control UI or MCP transcript but remains
  non-normative and must not be parsed.

Audit intent failure happens before dispatch and maps to `AUDIT_UNAVAILABLE`.
Audit outcome failure happens after dispatch and maps to `OUTCOME_UNKNOWN` with
the existing operation ID; it never implies that no side effect occurred.

`UNSUPPORTED_IDENTITY` may be returned only by control-plane validation before a
target is addressed (for example, while saving an allowlist rule). For any
model-plane request that names or implies a target, missing, blocked, weakly
identified, revoked, and unknown targets all return `TARGET_UNAVAILABLE` with
indistinguishable fields. This prevents target-existence and policy oracles.

Application catalog enumeration adds no model-plane error code. Disabled broad
inventory consent selects the `authorized_only` scope and may return an empty
successful list; it is not an error and reveals neither installed count nor
blocked entries. Invalid configuration, non-unlocked session, unavailable GIO
provider, deadline/rate limit, and unexpected normalization failures map to the
existing `CONFIG_INVALID`, `SESSION_LOCKED`, `PLATFORM_UNAVAILABLE`,
`DEADLINE_EXCEEDED`, `RATE_LIMITED`, and `INTERNAL_ERROR` codes respectively,
with no partial catalog. An error never authorizes filesystem, process, window,
or package-manager fallback.

Positive failure example (no target oracle):

```json
{"ok":false,"error":{"code":"TARGET_UNAVAILABLE","message":"target is unavailable","retryable":false}}
```

Post-dispatch uncertainty example:

```json
{"ok":false,"error":{"code":"OUTCOME_UNKNOWN","message":"action outcome is unknown","retryable":false,"operation_id":"e2725743-31bb-4fc8-84ae-fc4ac6da927c"}}
```

Compatibility is additive for non-normative messages and optional metadata
only. Adding a code, changing whether a code guarantees no dispatch, exposing a
new diagnostic category, or changing target-indistinguishability rules requires
an RFC and coordinated schema/client update.
