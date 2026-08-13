---
title: Platform adapter SPI v1
status: normative
version: 1
---

# Platform adapter SPI v1

The authoritative source signature is `crates/deskbot-platform/src/lib.rs`.
`DesktopPlatform: Send + Sync` returns a descriptor, capability set, and borrowed
trait objects for `WindowProvider`, `WindowA11yBinder`, `SessionStateProvider`,
`AppLauncher`, and `DesktopControlProvider`.

`WindowProvider::snapshot` returns one complete `WindowSet` with provider epoch,
monotonic revision, and normalized records. `activate` accepts only an opaque
handle from the current epoch and succeeds only after focus verification. Event
support is represented by capabilities; until the event-stream trait is frozen,
new production adapters must reconcile full snapshots after every native event.

`WindowRecord` contains epoch/revision, opaque handle, kind, extensible backend,
optional PID/title/workspace/minimized, focused state, typed identity evidence,
and adapter-private accessibility hints. Unknown native data remains `None`.

`WindowA11yBinder::bind(window, candidates)` returns an epoch-bound binding with
bus name, top-level object path, evidence, and authoritative or verified-fallback
quality. Empty, ambiguous, and temporarily unavailable results remain distinct.

`SessionStateProvider::state` returns unlocked, locked, transitioning, or
unknown; only unlocked permits work. `AppLauncher::launch_desktop_id` receives a
validated desktop ID, never model input. `DesktopControlProvider::status`
reports adapter integration state without exposing shell execution.

The Rust SPI is source-level, not a stable binary ABI. The executable baseline
is `deskbot-platform-fake`; adapter conformance currently consists of its tests,
GNOME adapter tests, and the scenarios linked from the testing strategy. Event
subscription and structured control enablement remain pre-production SPI gaps.

