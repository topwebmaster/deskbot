---
id: ADR-0007
status: accepted
date: 2026-08-13
---
# Same-UID Unix socket trust

Sockets use runtime-directory ownership, mode `0600`, and `SO_PEERCRED` UID
validation. This excludes other users but does not claim isolation from root or
a malicious process with the same UID.

