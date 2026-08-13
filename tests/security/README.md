# Security regression suite

Security regressions live primarily next to the types that enforce them so they
cannot be omitted when an individual crate is tested. The release harness maps
the following requirements to tests:

| Requirement | Test contract |
|---|---|
| DB-SEC-002 | Only a stable two-source `Unlocked` observation with all continuous watchers active may reach model-plane work. |
| DB-SEC-003 | A protected node's value reader is never invoked; sensitive input has redacted diagnostics and zeroizes on drop. |
| DB-SEC-005 | Failure to persist audit intent prevents the side-effect closure from running. |
| DB-SEC-006 | Conjunctive policy mismatch, duplicate identity match, stale ref, or action-kind substitution prevents dispatch. |
| DB-PERF-002 | Depth, node, value, serialized-byte, and deadline limits yield truthful partial snapshots. |

The final installed-system suite must additionally scan audit, journald, daemon
stderr, GUI logs, crash output, and release evidence for a generated sentinel.
Unit tests cannot prove absence from those external sinks.

## GNOME session gate

Deterministic session-gate tests cover event/query races, watcher loss,
unlock-signal handling, sleep/lock transitions, and monotonic invalidation:

```bash
CARGO_TARGET_DIR=/tmp/deskbot-security-target \
  cargo +stable test -p deskbotd session::tests
```

The ignored live test requires an unlocked GNOME Wayland session with the
session and system D-Bus available. It proves that all five ScreenShield/login1
subscriptions register and that the corroborated refresh can open the gate:

```bash
CARGO_TARGET_DIR=/tmp/deskbot-security-target \
  cargo +stable test -p deskbotd live_required_watchers -- --ignored --nocapture
```

Do not automate a real screen lock in an unattended release gate. Lock-event
cancellation needs a disposable nested/live session so the test controller is
not disconnected by the operation under test.
