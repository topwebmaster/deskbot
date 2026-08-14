---
title: Secure development rules
status: normative
version: 1
---

# Secure development rules

- Parse and validate at the boundary; domain code receives normalized types.
- Keep blocked/unknown mapping outside diagnostics returned to model-plane.
- Never add keyboard, pointer, coordinate, arbitrary action-index, command-line,
  environment, or URI variants to semantic operation types.
- Never obtain a protected value in order to redact it later.
- Keep sensitive payloads non-cloneable, non-serializable, and out of error
  sources, tracing fields, panic messages, snapshots, fixtures, and evidence.
- Bind side effects to server-issued refs and revalidate every epoch under the
  per-window serialization guard immediately before dispatch.
- Persist audit intent before dispatch. Do not downgrade audit failure to a
  warning or fallback sink.
- Apply depth, count, text, bytes, deadline, concurrency, and rate limits at
  their owning boundary; defaults are not substitutes for hard maxima.
- Treat a provider timeout, malformed tree, cycle, worker crash, unknown lock,
  and ambiguous identity as expected hostile inputs.
- A snapshot worker reply is untrusted input: validate its application bus,
  tree order, parent existence, unique provider token, protected/value
  invariant, action tags, all counts/fields, exact end-of-frame and total size
  before issuing refs.
- Event-derived accessibility state needs a live listener epoch, contiguous
  local sequence and exact snapshot barrier. Gap, overflow or listener loss
  invalidates the whole cache; never reconcile by guessing.
- A platform-specific workaround may return `Unsupported`; it may not weaken a
  core invariant.

Security-sensitive reviews must show the negative test that would fail if the
control were removed. Source tests are necessary but installed-system evidence
is required for sockets, journald, process isolation, packaging modes, and
sentinel leak scans.
