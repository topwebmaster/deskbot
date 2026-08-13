---
title: Security review checklist
status: normative
version: 1
---

# Security review checklist

- [ ] Authorization occurs before provider access, caching, waits, or disclosure.
- [ ] All configured selectors are conjunctive and ambiguity grants nothing.
- [ ] Lock/unknown state, policy change, owner loss, restart, and window lifetime invalidate refs.
- [ ] All required ScreenShield/login1 watchers registered before `Unlocked` can be published.
- [ ] Unlock/resume/property-change signals close the gate until a complete two-source refresh.
- [ ] A lock, owner-loss, bus-loss, or sleep event racing a refresh wins over a late reply.
- [ ] Session epoch change cancels waits/pre-dispatch work and clears accessibility caches.
- [ ] The requested semantic kind and provider target came from the current ref.
- [ ] No keyboard, pointer, coordinate, raw index, argv, URI, or environment path was added.
- [ ] Protected values are never requested; sensitive input cannot enter formatting or persistence.
- [ ] Audit intent is durable before side-effect dispatch.
- [ ] Time, depth, count, bytes, concurrency, and circuit limits remain hard and truthful.
- [ ] Errors expose no blocked metadata, native handle, policy detail, title, or echoed payload.
- [ ] Negative tests cover stale, ambiguous, unavailable, timeout, malformed, and audit-failure paths.
- [ ] Threat model, capability matrix, known limitations, and release evidence are updated where applicable.
