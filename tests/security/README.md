# Security regression suite

Security regressions live primarily next to the types that enforce them so they
cannot be omitted when an individual crate is tested. The release harness maps
the following requirements to tests:

| Requirement | Test contract |
|---|---|
| DB-SEC-002 | Only the platform-neutral `Unlocked` state may reach model-plane work. |
| DB-SEC-003 | A protected node's value reader is never invoked; sensitive input has redacted diagnostics and zeroizes on drop. |
| DB-SEC-005 | Failure to persist audit intent prevents the side-effect closure from running. |
| DB-SEC-006 | Conjunctive policy mismatch, duplicate identity match, stale ref, or action-kind substitution prevents dispatch. |
| DB-PERF-002 | Depth, node, value, serialized-byte, and deadline limits yield truthful partial snapshots. |

The final installed-system suite must additionally scan audit, journald, daemon
stderr, GUI logs, crash output, and release evidence for a generated sentinel.
Unit tests cannot prove absence from those external sinks.

