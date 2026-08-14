---
title: Authorization model
status: normative
version: 1
---

# Authorization

Deskbot authorizes an application identity, never a title, accessibility name,
window class alone, PID alone, or client-provided native handle. Authorization
precedes accessibility binding, traversal, cache population, wait registration,
focus, launch result disclosure, and every side effect.

Application catalog disclosure has two server-selected scopes. The
deny-by-default `authorized_only` scope shows only visible GIO entries carrying
an unambiguous active `launch` grant. The broader `installed_inventory` scope
requires separate explicit user consent through the control plane. That consent
is metadata disclosure only: it grants no launch, window read, focus,
accessibility traversal, or action authority. The model cannot request a scope.

## Policy validation

Aliases are unique ASCII identifiers matching
`[a-z0-9][a-z0-9_-]{0,63}`. Every configured selector participates through
logical AND. `read` or `act` requires at least one strong selector:
canonical executable identity, Snap identity, or Flatpak identity. Desktop ID,
GTK application ID, and WM class are corroborating evidence only. `act`
requires `read`; `launch` requires a configured desktop ID resolved by GIO.

The complete candidate configuration is validated before publication. Any
invalid rule rejects the whole candidate set. The previous policy is not used
as a silent fallback because the operator may believe a revocation succeeded.

For a disclosed application, `launch_alias` is present only when exactly one
active rule grants `launch` for the internal canonical desktop ID. The model
still launches only by that alias through `deskbot_launch_app`; learning a name,
generic name, or description never creates authority. Desktop IDs and selector
evidence remain internal. More than one launch rule for the same desktop ID is
ambiguous and closes catalog disclosure rather than selecting one alias.

## Matching and ambiguity

Normalized identity evidence comes from the platform/process boundary. A rule
matches only if every one of its selectors has equal evidence. Zero matches is
`Unavailable`. More than one match is an authorization error and grants
nothing. Model-plane callers receive the same `TARGET_UNAVAILABLE` response for
unknown and unauthorized targets; `blocked` exists only as local control-plane
terminology.

Authorization does not prove that an AT-SPI top-level belongs to the window.
Binding is a second, fail-closed decision. Both checks must succeed before any
provider method is called.

Accessibility candidate discovery is scoped to the already-authorized window
PID. Deskbot asks the accessibility bus daemon for each registered
application's Unix peer PID before calling that application's accessible
objects. A successfully obtained different PID proves that application cannot
be a candidate for this binding, so it is skipped and its inaccessibility does
not make the target-scoped result incomplete. A matching PID or a PID lookup
failure remains relevant. Failure to enumerate or read binding evidence from
such an application marks discovery incomplete, so PID/title fallback cannot
claim uniqueness. Exact authoritative Mutter bus/path hints may still bind a
unique discovered candidate; no inaccessible unrelated application weakens
ambiguity handling for the authorized PID.

## Epochs and revocation

A server-issued ref is stored in an in-memory registry and bound to the tuple:

```text
daemon epoch + platform epoch + policy epoch + window lifetime + generation
```

It also binds the authorized window, node, semantic operation kind, and exact
provider action selected during snapshot construction. A client cannot supply
an AT-SPI action index or substitute `set_text` for a published `invoke` ref.
The public window ID is first resolved to an authoritative internal window key;
the ref must contain that same key. A mismatch fails before audit or dispatch,
and serialization/provider routing use the resolved key rather than client text.

Policy replacement, invalid configuration, session lock/unknown state, platform
owner loss, daemon restart, window replacement, or snapshot generation change
invalidates the affected refs before model-plane work resumes. Revocation is
published atomically, cancels waits, clears unauthorized cache entries, and
removes windows before the control response acknowledges success.

Inventory-consent revocation follows the same atomic publication rule: it
increments `policy_epoch` and returns the effective catalog scope to
`authorized_only` before the control response succeeds. A catalog response is
derived under one policy epoch and never mixes old and new alias decisions.

## Side-effect order

Under the per-window serialization guard, execution order is:

1. require known-unlocked session state;
2. re-resolve current policy and process identity;
3. verify platform/window lifetime and accessibility binding;
4. resolve the server-issued action ref against all current epochs;
5. persist a redacted audit intent;
6. dispatch exactly the published semantic operation;
7. record success, failure, or unknown outcome.

Failure in steps 1–5 guarantees no dispatch. A deadline after step 6 may return
`OUTCOME_UNKNOWN`; idempotency state prevents blind replay.

AT-SPI side effects cross a separate process boundary after audit. The parent
starts a fresh worker scoped to one confirmed application/top-level/target,
sends only non-sensitive setup, waits for `READY`, rechecks `session_epoch`, and
only then sends the execute marker and any sensitive text over stdin. Session
change or setup timeout before that marker guarantees no provider dispatch.
Timeout, worker crash, or cancellation after the marker returns
`OUTCOME_UNKNOWN` and kills/reaps the process. Repeated failures open a circuit
only for the affected AT-SPI application bus identity.

Before emitting `READY`, the worker follows at most 64 bounded
`Accessible.Parent` links and requires the target chain to terminate at the
exact top-level selected by the platform binder. Same application bus identity
alone is insufficient. Cycles, null parents, excessive depth, a different
top-level, or any provider failure reject the request without an execute marker.
The worker also re-reads the advertised action descriptor. Invoke refs bind the
index and an exact length-delimited encoding of name, description, and
keybinding; selection refs bind the index, child object identity, and bounded
accessible name. Reorder, path reuse, descriptor mutation, or child replacement
therefore fails closed instead of applying the old numeric index to new UI
state. These identities remain inside the opaque in-memory ref registry and
private worker protocol; they are never serialized to MCP.

`select` additionally carries the requested value as sensitive post-`READY`
payload. It must exactly equal the currently re-read child accessible name
before `SelectChild` is called. The legacy internal worker form lacking that
value is retained only for source transition and is always rejected before a
worker is spawned.

The runner accepts an absolute caller deadline. Expiry before spawn, after
setup, or immediately before `EXECUTE` returns guaranteed-no-dispatch
`DEADLINE_EXCEEDED`; after `EXECUTE` it kills the worker and returns
`OUTCOME_UNKNOWN`. Both setup and action waits use the smaller of their local
budget and the remaining caller deadline.

After execute, the parent polls both the worker response and session epoch at
intervals no greater than 20 milliseconds. A lock transition therefore kills
the worker promptly rather than waiting for the full action deadline, while
still reporting unknown outcome because dispatch may already have occurred.

## Continuous session gate

The GNOME runtime does not treat a successful point-in-time lock query as a
durable authorization fact. Five independently registered D-Bus watchers feed
a private fail-closed publication gate:

- `org.gnome.ScreenSaver.ActiveChanged` from the direct
  `org.gnome.Shell.ScreenShield` owner;
- `NameOwnerChanged` for `org.gnome.Shell.ScreenShield`;
- login1 `PropertiesChanged` signals, including user `Display` and graphical
  session properties;
- login1 `PrepareForSleep`;
- `NameOwnerChanged` for `org.freedesktop.login1`.

All five subscriptions must be active before the gate can publish `Unlocked`.
An active lock signal publishes `Locked`; sleep/resume publishes
`Transitioning`; an unlock signal, property change, owner replacement,
malformed signal, listener termination, or bus loss publishes `Unknown`.
Neither an unlock signal nor resume can reopen the model plane. Reopening
requires a new complete ScreenShield plus login1 observation.

Every event increments an internal session epoch even when the externally
visible state was already closed. A refresh captures the event revision before
querying and can publish its result only if that revision is unchanged. Thus a
late `Unlocked` reply cannot overwrite a lock, owner-loss, or sleep event that
raced the query.

The current daemon must still perform orchestration cleanup using that epoch:
cancel waits and pre-dispatch work, clear accessibility caches, and bind issued
references to the session epoch. Until those consumers are wired, the gate is
security-complete for denying new bounded read requests, but it is not evidence
that already-dispatched future semantic actions can be forcibly cancelled.
