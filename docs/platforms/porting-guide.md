# Porting guide

Start from [`docs/index.md`](../index.md), the
[`deskbot-platform` SPI](../architecture/platform-adapter.md), this guide, the
[backend template](backend-template.md), and the fake adapter in
`crates/deskbot-platform-fake`. A port must not read or copy the GNOME extension
to discover portable behavior; GNOME is evidence for one adapter, not a hidden
core specification.

1. Implement every `deskbot-platform` trait without importing the adapter into core.
2. Keep native handles private and epoch-scoped.
3. Publish precise capabilities for one OS/compositor/version tuple.
4. Provide authoritative binding or a unique, verified fallback; otherwise fail.
5. Pass platform, identity, lock, reconnect, focus verification, and unsupported-path conformance tests.
6. Add install, lifecycle, limitations, and evidence documentation.

No changes to MCP, policy, references, accessibility snapshot types, or UI domain
model are permitted merely to accommodate a new backend. A needed change starts
as an RFC and must preserve existing adapters.

Minimum conformance before a capability can be `supported`:

- a full snapshot agrees with the event/reconciliation stream;
- revision is monotonic within an epoch and reconnect changes epoch;
- create/change/remove/focus/minimize/workspace unknowns remain truthful;
- activation returns success only after focus is observed;
- restart leaves no phantom windows or valid old handles;
- all configured identity selectors are conjunctive and PID reuse/spoofing fail;
- binding is exact authoritative or one unique verified fallback; ties fail;
- startup with unknown lock state, source loss, lock and transition all close
  model-plane and invalidate prior refs;
- unsupported capabilities return a stable honest error and have no coordinate,
  screenshot, OCR, synthetic, or adapter-specific MCP fallback.

Add one environment row and all applicable capability rows to
[`platform-capabilities.toml`](platform-capabilities.toml). A claim names an OS,
desktop/compositor, adapter version, architecture, test environment and evidence
date; never add a generic “Wayland” row. Run `sh scripts/check-docs.sh` so the
checked-in Markdown projection and mandatory vocabulary remain synchronized.
