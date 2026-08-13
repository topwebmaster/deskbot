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
