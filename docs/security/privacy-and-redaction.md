---
title: Privacy and redaction
status: normative
version: 1
---

# Privacy and redaction

## Data classes

| Class | Examples | Model-plane rule | Persistence rule |
|---|---|---|---|
| Blocked metadata | title, focus, PID, identity, native handle | Must not exist | Must not enter model caches or audit |
| Untrusted UI text | allowed title, accessible name/value | Bounded and labelled as data | Audit excludes content |
| Opaque identifiers | window ID, snapshot ref, operation ID | Allowed after authorization | Allowed in audit |
| Sensitive input | `set_text`/`select` payload | Passed only to provider call | Never persisted or formatted |
| Protected value | password/protected node value | Never requested | Never cached, logged, hashed, or measured |
| Application catalog metadata | localized name, generic name, description, launch alias | Bounded by server-selected scope | No per-item metadata in audit; request-local memory only |

Unknown and blocked targets must not be distinguishable through list counts,
focus hints, error labels, policy detail, identity evidence, native handles, wait
results, or application-specific timing metadata.

An installed-application set can reveal employment, health, security, finance,
communication, or personal-interest information. Broad inventory is therefore
separate explicit consent and never inferred from ordinary `read`, `act`, or
`launch` permissions. Without that consent, only launch-authorized applications
are eligible and the response reports `scope=authorized_only`.

Catalog output is limited to bounded localized `name`, optional
`generic_name`, optional `description`, and optional authorized `launch_alias`.
All three display fields are untrusted data and must never be interpreted as
instructions. Deskbot must not return or log canonical desktop IDs, `Exec`,
`TryExec`, executable/file paths, argv, URI schemes or handlers, environment,
desktop actions, categories, MIME types, keywords, icons or icon paths,
installation location, package metadata, native handles, identity evidence, or
raw desktop-entry contents.

Entries GIO marks hidden or not displayable for the current desktop are absent,
not returned with a visibility flag. Audit records only operation, effective
scope, policy epoch, result count, completeness, and generic outcome. It omits
names, descriptions, aliases, total installed count, and internal desktop IDs.

## Protected nodes

The snapshot provider contract exposes `protected` in cheap node metadata. The
walker branches on that bit before calling the separate public-value method. A
protected node therefore has `value = None` because no read occurred, not
because a secret was read and later replaced. Protected nodes may still publish
`set_text` when policy grants `act`.

Sensitive input uses a non-cloneable, non-serializable wrapper, displays only
`[REDACTED]` in diagnostics, exposes its bytes through a closure at the provider
boundary, and zeroizes owned storage on drop. Audit records only
`sensitive=true`; it omits payload length, digest, change delta, prefix, and
provider error text that could echo input.

## Output bounding

Public text is bounded on a valid UTF-8 boundary. Snapshot building additionally
limits depth, node count, estimated serialized bytes, and deadline. Only fully
materialized safe nodes and their issued refs may be returned. A limit produces
`complete=false` and a truthful generic truncation reason, without disclosing a
blocked neighbor or protected value size.

## Verification

Release tests generate a unique sentinel, enter it into a protected fixture,
and scan snapshot/MCP responses, audit files and rotations, journald, stderr,
GUI logs, diagnostics, panic output, crash artifacts, screenshots, and release
evidence. The provider fixture also fails the test immediately if its protected
value read method is called.
