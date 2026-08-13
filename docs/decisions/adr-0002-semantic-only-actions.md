---
id: ADR-0002
status: accepted
date: 2026-08-13
---
# Semantic-only actions

v0.1 invokes only operations published by AT-SPI Action, Text, EditableText, or
Selection. Named keys, coordinates, libei, portals, XTest, and hidden synthetic
fallbacks are excluded. Unsupported semantics return `UNSUPPORTED_ACTION`.

