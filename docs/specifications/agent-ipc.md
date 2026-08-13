---
title: Agent IPC v1
status: normative
version: 1
---

# Agent IPC v1

Socket: `$XDG_RUNTIME_DIR/deskbot.sock`; mode `0600`; peer UID verified with
`SO_PEERCRED`. Frames are four-byte big-endian length followed by UTF-8 JSON,
with a hard 1 MiB limit. Each request carries UUID, protocol version, absolute
deadline, plane, method, and parameters. Partial, oversized, malformed, slow,
expired, and over-concurrency clients are rejected without dispatch.

Cancellation targets a request UUID. A timeout before dispatch is
`DEADLINE_EXCEEDED`; after side-effect dispatch it is `OUTCOME_UNKNOWN` with an
operation ID. No request may extend its original maximum deadline.

The runtime directory must be a real directory owned by the daemon effective
UID with no group/other permission bits. Peer credentials are compared with the
effective UID, not an environment-selected directory owner. The current
skeleton limits each plane to 64 concurrent connections, 128 requests per
connection, and a five-second deadline for every complete frame read.
