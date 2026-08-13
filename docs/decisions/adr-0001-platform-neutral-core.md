---
id: ADR-0001
status: accepted
date: 2026-08-13
---

# Platform-neutral core and adapter SPI

Deskbot separates normalized contracts from desktop adapters. GNOME is the first
implementation, not a core dependency. AT-SPI is a Linux-wide provider, while
window-to-top-level binding belongs to the platform adapter.

Consequences: native handles are opaque and epoch-scoped; adapters declare
capabilities; a second fake adapter must pass conformance unchanged; the SPI is
source-compatible Rust rather than a stable binary ABI.

