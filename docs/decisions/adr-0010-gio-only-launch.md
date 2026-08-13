---
id: ADR-0010
status: accepted
date: 2026-08-13
---
# GIO-only launch

Model-plane supplies an alias. Core resolves one configured desktop ID and uses
GDesktopAppInfo/GAppInfo. Paths, commands, argv, URIs, environment, and shell
fragments are never accepted.

