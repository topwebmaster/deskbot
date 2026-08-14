---
title: Security review checklist
status: normative
version: 1
---

# Security review checklist

- [x] Authorization occurs before provider access, caching, waits, or disclosure.
- [x] All configured selectors are conjunctive and ambiguity grants nothing.
- [x] Lock/unknown state, policy change, owner loss, restart, and window lifetime invalidate refs.
- [x] All required ScreenShield/login1 watchers registered before `Unlocked` can be published.
- [x] Unlock/resume/property-change signals close the gate until a complete two-source refresh.
- [x] A lock, owner-loss, bus-loss, or sleep event racing a refresh wins over a late reply.
- [x] Session epoch change cancels waits/pre-dispatch work and clears accessibility caches.
- [x] The requested semantic kind and provider target came from the current ref.
- [x] No keyboard, pointer, coordinate, raw index, argv, URI, or environment path was added.
- [x] Protected values are never requested; sensitive input cannot enter formatting or persistence.
- [x] AT-SPI binding is confirmed before provider construction and `GetApplication` still matches.
- [x] Password role is rechecked before every `Text.GetText`; clear does not read old text.
- [x] Only AT-SPI Action, EditableText, Text, and Selection calls are reachable; no Component focus/coordinates or device input.
- [x] AT-SPI time, application, candidate, child, interface, action, field, text, snapshot and private-reply limits remain hard and truthful.
- [x] Snapshot traversal runs in a fresh killable worker; refs are issued only after the bounded private reply is validated.
- [x] Cache/object-event gaps, listener loss, snapshot races and dirty-set overflow invalidate incremental state.
- [x] Audit intent is durable before side-effect dispatch.
- [x] Audit symlinks and malformed rotations fail closed; bounded rotation retains three archives; storage write/sync errors deny a new intent.
- [x] AT-SPI effect worker reaches `READY` and session epoch is rechecked before execute.
- [x] Sensitive input travels only through post-READY stdin, never argv/env/setup/stderr.
- [x] Pre-dispatch timeout guarantees no effect; post-dispatch failure maps to `OUTCOME_UNKNOWN`.
- [x] Timeout/crash workers are killed and reaped; effect circuit and concurrency state are isolated per application.
- [x] Time, depth, count, bytes, concurrency, and circuit limits remain hard and truthful.
- [x] Errors expose no blocked metadata, native handle, policy detail, title, or echoed payload.
- [x] Negative tests cover stale, ambiguous, unavailable, timeout, malformed, audit-failure and protected-role paths.
- [x] Threat model, privacy contract, test instructions, known limitations and release evidence are updated where applicable.

## Evidence used for this review

- `deskbot-atspi`: 41 deterministic tests passed sequentially; one explicitly
  ignored live-bus discovery test is covered by installed behavior evidence.
- `tests/security/runtime_contracts.rs`: stale session, exact action binding,
  sensitive-input audit redaction and cyclic-tree fail-closed contracts.
- `deskbotd::session::tests`: two-source stable refresh and event/query race
  contracts; the live watcher registration test remains an installed-session
  release gate.
- `deskbotd::audit::tests`: no-follow symlink rejection, bounded rotation and
  malformed-row rejection. `deskbot-core::audit::tests` proves an unavailable
  intent sink prevents the effect closure; this is also the disk-full/error
  contract because append and `sync_data` errors propagate without fallback.
- IPC framing tests cover the 1 MiB rejection before payload read. Daemon
  integration covers five-second slow/partial-frame termination and a bounded
  128-request connection lifetime; installed-socket behavior remains package
  evidence rather than a property of the AT-SPI crate.
