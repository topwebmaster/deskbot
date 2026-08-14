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
| DB-SEC-008 | Snapshot traversal runs in a killable worker; malformed/oversized replies, wrong application objects, protected values and hung workers are rejected. |
| DB-SEC-009 | Cache/object event gaps, listener loss, snapshot races and bounded dirty-set overflow invalidate incremental state. |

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

## Linux AT-SPI transport

The normal crate suite covers opaque object validation, exact action-key
parsing, state decoding, protected-value no-read, sensitive payload redaction,
stale session epochs, bounded traversal, killable isolated snapshots, private
reply validation, Cache/object-event reconciliation, hard per-application
worker concurrency and per-application circuit state:

```bash
CARGO_TARGET_DIR=/tmp/deskbot-atspi-target \
  cargo +stable test -p deskbot-atspi
```

Read-only live discovery checks the real `org.a11y.Bus` address and bounded
registry/application/top-level enumeration. Sandboxed applications that deny
AT-SPI through AppArmor make discovery `complete=false` and are isolated from
the remaining candidates:

```bash
CARGO_TARGET_DIR=/tmp/deskbot-atspi-target \
  cargo +stable test -p deskbot-atspi \
  live_bus_discovery_and_top_level_enumeration -- --ignored --nocapture
```

The live test does not invoke actions or read arbitrary application text.

Worker-process regressions use executable fixtures and verify:

- stale session epoch prevents worker spawn;
- setup timeout kills and reaps a worker before execute and therefore
  guarantees no effect;
- timeout after execute is reported as unknown outcome;
- session invalidation after execute kills promptly and remains unknown;
- three failures open only the affected application's circuit;
- another application remains dispatchable;
- sensitive text is absent from argv and the pre-READY setup frame.

Snapshot-worker regressions additionally verify:

- limits exceeding v1 maxima fail before spawn;
- a hung traversal is killed and reaped at 300 ms or the earlier caller deadline;
- the reply is capped at 1 MiB and decoded under the public 1000-node,
  4096-byte-field and 256-KiB snapshot budgets;
- protected/value contradiction, wrong application bus, duplicate/orphan tree,
  unknown action/reason tag and trailing bytes are rejected;
- public refs are absent from the worker protocol and must be issued by the
  daemon only after decode and epoch revalidation.

The shell-fixture worker tests share host scheduling and should be run with
`--test-threads=1` for release evidence; parallel execution may turn a very
short fixture deadline into a setup failure without changing the production
contract.

The production worker binary is `deskbot-atspi-worker`. Release packaging must
install it at an explicit daemon-configured path such as
`/usr/libexec/deskbot-atspi-worker`; PATH lookup is not a trusted release
configuration.

## Performance and resource budgets

Security-owned hard budgets are part of the implementation, not benchmark
expectations:

| Boundary | Hard budget | Failure behavior |
|---|---:|---|
| Linux AT-SPI method | 100 ms | provider failure / partial snapshot |
| Isolated snapshot, cold | 300 ms | worker killed and reply discarded |
| Snapshot depth | 20 | `complete=false`, depth truncation |
| Snapshot nodes | 1000 | `complete=false`, node-count truncation |
| Public value/provider field | 4096 UTF-8 bytes | boundary truncation or malformed provider |
| Public snapshot estimate | 256 KiB | `complete=false`, byte-budget truncation |
| Private snapshot reply | 1 MiB transport cap plus decoded public bounds | malformed reply, no refs issued |
| Semantic provider call | 2 s | post-dispatch `OUTCOME_UNKNOWN` |
| Concurrent semantic workers | 8 per AT-SPI application | fail closed before spawn |
| Circuit breaker | 3 failures/30 s; open 30 s | affected application only |

Unit tests use zero/short deadlines and oversized fixtures to prove enforcement
without depending on host speed. Release performance evidence must separately
measure p50/p95/p99 on the target Ubuntu 26.04 image; a fast development-host
run does not replace the hard-bound tests and is not accepted as target-image
latency evidence.
