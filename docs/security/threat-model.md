---
title: Threat model
status: normative
version: 1
---

# Threat model

## Claims and non-claims

Deskbot prevents an MCP client from observing or acting on applications outside
explicit policy, prevents stale or invented actions, and contains a faulty
accessibility provider to its application worker. It does not isolate the user
from root or an arbitrary malicious process already running as the same Unix
UID. Socket mode and peer credentials prevent cross-user access, not same-user
sandbox escape.

Protected assets are desktop content, action authority, application-launch
authority, installed-application inventory, policy integrity, audit integrity,
availability of unrelated apps,
and privacy of blocked windows, protected values, and sensitive input.

## Trust boundaries

```mermaid
flowchart LR
    Model["Untrusted MCP client"] --> Agent["Agent IPC boundary"]
    Panel["Untrusted WebView text"] --> Control["Restricted control IPC"]
    Agent --> Core["Policy, refs, audit gate"]
    Control --> Core
    Core --> Worker["Killable per-app AT-SPI worker"]
    Core --> Platform["Desktop platform adapter"]
    Worker --> App["Untrusted accessibility provider"]
    Platform --> Desktop["Desktop compositor/session"]
```

The model, application UI text, AT-SPI provider, malformed local socket peer,
and WebView content are untrusted. The policy/ref/audit core is trusted. A
platform adapter is trusted only to report evidence; its claims are validated
and ambiguity still fails closed.

## Abuse cases and controls

| Threat | Required controls | Negative evidence |
|---|---|---|
| Spoofed window/class/title | Strong selector plus conjunctive evidence; separate accessibility binding | One mismatched selector and ambiguous rules grant nothing |
| PID reuse or backend restart | Process lifetime evidence, platform epoch, window lifetime | Old ref cannot dispatch after either change |
| Client invents or mutates action | In-memory opaque-ref registry binds exact semantic target | Unknown ref and action-kind substitution fail |
| Protected value disclosure | Never call value reader; redacted zeroizing input | Sentinel absent from every output/sink |
| Prompt injection in UI | Treat names/titles/values as bounded untrusted data | UI text cannot reach policy, shell, or tool dispatch |
| Hung/malformed AT-SPI provider | Per-call deadline, hard traversal limits, fresh killable snapshot/effect workers, per-app effect circuit breaker | Snapshot timeout/crash yields no trusted reply; pre-dispatch effect timeout is guaranteed absent; post-dispatch timeout is unknown; one app circuit does not block another |
| Lock race or observer loss | Five required ScreenShield/login1 watchers close a revisioned gate before re-query; only a stable two-source refresh reopens it | Concurrent event defeats a late unlock reply; missing/failed watcher remains `Unknown` |
| Audit unavailable | Durable redacted intent before dispatch | Failing sink leaves side-effect counter unchanged |
| Target enumeration oracle | Blocked and unknown share response and model-visible behavior | Direct probes are indistinguishable |
| Installed-software profiling | Server-selected authorized-only default; separate consent for installed inventory; bounded GIO-visible entries | Default scope omits ungranted entries and yields no total installed count |
| Desktop-entry injection/leakage | Display fields remain untrusted data; desktop IDs, commands, paths, argv, URI, environment, actions, categories, icons, and raw entry text are absent | Malicious fixture cannot add fields or influence launch, policy, or tool dispatch |
| Synthetic-input escalation | Keyboard/pointer/coordinate operations absent from internal and public types | Schema/type tests cannot construct them |
| AT-SPI object substitution | Platform binder selects one application/top-level pair; transport rechecks `Accessible.GetApplication`; worker proves a bounded target-to-exact-top-level parent chain before `READY` | Mismatched application root, different top-level, null parent, cycle, and excessive ancestry are rejected before execute |
| AT-SPI action reorder or child reuse | Re-read exact length-delimited descriptors bind invoke identity; selection binds index, child object, accessible name, and exact requested value | Reordered/mutated action and replaced/mismatched selection child fail before provider side effect |
| AT-SPI sandbox denial or oversized graph | Per-method timeout and hard application/child/interface/action/field/text/candidate bounds; inaccessible application produces truthful partial discovery | One denied application cannot expose metadata or make other candidates silently complete |
| Unrelated inaccessible AT-SPI application | Query accessibility-bus peer PID before tree traversal; skip only a proven-different PID; matching or unknown PID remains fail-closed | A denied different-PID app does not block target binding, while the same denial with unknown/target PID makes fallback discovery incomplete |

## Residual risks

- Desktop and accessibility APIs can report stale or incomplete evidence;
  ambiguity and unsupported states reduce functionality rather than relaxing
  checks.
- Timing can never be perfectly identical across all local failures. Deskbot
  removes target-specific labels/data and avoids deliberate per-app timing
  differences; it does not claim side-channel resistance against same-UID code.
- Audit outcome recording can fail after a side effect has already been
  dispatched. The durable intent remains, the result becomes an operational
  integrity failure, and callers must not infer that the effect was rolled back.
- Zeroization reduces accidental retention but cannot prove removal of prior OS,
  allocator, provider, or client copies.
- The continuous gate denies new work immediately, but forcibly cancelling an
  operation already dispatched to an external provider is not guaranteed.
  Pre-dispatch work, waits, refs, and accessibility caches must consume the
  session epoch before those features can claim complete lock-transition
  cancellation.
- Linux snapshot traversal and semantic effects use separate fresh killable
  worker processes. The daemon validates the bounded private snapshot reply and
  issues public refs only after successful decoding. The Cache/object event
  reconciler uses a listener epoch, local sequence, snapshot barrier and bounded
  dirty set; listener loss, sequence gaps and overflow invalidate it. The
  current v0.1 correctness path still performs a fresh isolated snapshot rather
  than trusting an event-derived incremental tree, so missing events reduce
  performance rather than returning silently stale state.
- Worker process isolation contains hangs and ordinary crashes, but is not a
  sandbox against a malicious process already running as the same Unix UID.
  This is consistent with the Unix-socket trust non-claim.
- Strong executable identity requires the single user daemon to resolve
  `/proc/<pid>/exe` and read `/proc/<pid>/stat`. The packaged user unit omits
  four mount-namespace directives that make those reads fail on Ubuntu 26.04;
  all remaining process restrictions stay enabled. This does not expand the
  stated trust claim to malicious processes of the same UID.

Any change to these claims, trust boundaries, semantic-only action set, lock
gate, identity strength, audit ordering, or protected-value handling requires a
security ADR/RFC and new negative evidence in the same change.
