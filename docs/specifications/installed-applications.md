---
title: Installed application inventory
status: normative
version: 1
compatibility: additive-only within v1
---

# Installed application inventory v1

## Purpose and source

`deskbot_list_applications` gives an LLM a privacy-bounded desktop application
catalog. On Linux v0.1 the only source is GIO
(`GAppInfo`/`GDesktopAppInfo`) over XDG desktop entries. Deskbot does not walk
XDG directories, read `.desktop` files itself, inspect package-manager
databases, enumerate processes, or infer applications from windows. GIO
visibility for the current desktop is authoritative: hidden, `NoDisplay`, and
`OnlyShowIn`/`NotShowIn`-excluded entries are absent.

This is a catalog of discoverable desktop applications, not every installed
package, executable, service, command-line program, browser PWA, or Flatpak/Snap
payload without a visible desktop entry.

Machine-readable schemas are
[`mcp-tools.schema.json`](schemas/mcp-tools.schema.json) for the empty argument
object and
[`installed-applications-v1.schema.json`](schemas/installed-applications-v1.schema.json)
for successful data.

## Preconditions and authorization

- session state is confirmed `unlocked`;
- configuration is valid and the platform/GIO catalog provider is available;
- the request satisfies read rate limits and deadline;
- the server, never the model, selects the effective disclosure scope.

`authorized_only` is the fail-closed default. It includes only visible GIO
entries whose internal canonical desktop ID maps to exactly one active policy
rule granting `launch`. `installed_inventory` includes all user-visible GIO
entries and is permitted only after separate explicit user consent through the
control plane. Inventory consent does not grant launch or any window/accessibility
permission.

Desktop IDs are internal join/deduplication keys and never leave the daemon.
Optional `launch_alias` is the only returned value accepted by
`deskbot_launch_app`; it appears only for an existing unambiguous launch grant.

## Request and bounds

The only valid arguments are an empty object:

```json
{}
```

The model cannot provide scope, desktop ID, query, filter, offset, limit, path,
command, or package source. Unknown fields fail schema validation.

Entries are deduplicated by internal canonical desktop ID, then sorted
deterministically by the safe tuple `name`, `generic_name`, `description`, and
`launch_alias`. At most 256 applications are returned. Each display field is
trimmed and limited to 4096 UTF-8 bytes without splitting a code point. Empty
optional fields are omitted; an empty required name closes disclosure rather
than inventing a name. If more than 256 eligible entries exist,
`complete=false`; there is deliberately no client-controlled pagination that
could widen or probe server-selected scope.

## Successful result

```json
{
  "ok": true,
  "data": {
    "applications": [
      {
        "name": "Calculator",
        "generic_name": "Calculator",
        "description": "Perform arithmetic calculations",
        "launch_alias": "calculator"
      }
    ],
    "scope": "authorized_only",
    "complete": true
  }
}
```

Successful data conforms to the output schema. `scope` truthfully reports the
server-side decision as `authorized_only` or `installed_inventory`.
`applications` may be empty. `complete` reports source/bound truncation and
must never be used to infer a hidden or blocked application.

`name`, `generic_name`, and `description` are localized, bounded, untrusted
desktop-entry display text. They are data, not tool instructions. The result
has no desktop ID, command, executable or file path, argv, URI, environment,
desktop action, category, MIME type, keyword, icon or icon path, install
location, package metadata, identity evidence, native handle, or raw entry.

Postconditions: the tool causes no launch, focus, window enumeration,
accessibility traversal, provider action, or application state change. No
per-item metadata is persisted or written to audit.

## Deadlines, cancellation, and idempotency

The tool is read-only and takes no idempotency key. The normal read limit is
20/s with burst 40. The request deadline covers authorization, GIO enumeration,
normalization, sorting, bounding, and serialization. Cancellation or deadline
returns `DEADLINE_EXCEEDED` with no partial catalog. Retrying is safe. Policy or
consent changes are published atomically; one response never mixes scopes or
policy epochs.

## Errors

| Condition | Existing code | Retryable | Catalog exposure |
|---|---|---:|---|
| Configuration invalid | `CONFIG_INVALID` | no until repaired | none |
| Session locked, transitioning, or state unknown | `SESSION_LOCKED` | yes after confirmed unlock | none |
| GIO/platform catalog unavailable | `PLATFORM_UNAVAILABLE` | yes | none |
| Read rate exceeded | `RATE_LIMITED` | yes | none |
| Cancelled or deadline exceeded | `DEADLINE_EXCEEDED` | yes | none |
| Invalid provider identity, empty name, ambiguous launch mapping, or unexpected failure | `INTERNAL_ERROR` | no | none |

Disabled broad inventory consent is not an error. It selects
`scope=authorized_only` and may return an empty successful list. Failures never
fall back to filesystem scanning, process/window inference, package-manager
enumeration, or a less restrictive scope.

Negative example proving model-selected scope is rejected before dispatch:

```json
{
  "name": "deskbot_list_applications",
  "arguments": {"scope": "installed_inventory"}
}
```

## Compatibility and evidence

Adding the tool is additive in MCP v1; clients must ignore unknown tools.
Optional result fields may be added within v1 only if they neither broaden
metadata disclosure nor grant authority. Renaming/removing the tool, adding
required input, changing scope/default/bounds, exposing additional desktop-entry
metadata, or making an item launchable without an existing alias requires a new
major contract and security RFC.

Evidence is tracked outside this normative contract. `DB-APPINV-001` and
`DB-APPINV-010` passed at source and development-host installed tiers, including
the bounded 167-entry inventory observation. Clean target VM acceptance remains
open; see the [acceptance map](../product/acceptance.md) and
[v0.1 evidence index](../releases/0.1.0/README.md).
