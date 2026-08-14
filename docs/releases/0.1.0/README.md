---
title: Deskbot 0.1.0 release evidence index
status: development-candidate
version: 0.1.0
---

# Deskbot 0.1.0 evidence

This directory deliberately separates evidence tiers:

- [source evidence](source-evidence.md) — exact commands and source-suite results;
- [package evidence](package-evidence.md) — artifact metadata, layout and package tests;
- [installed evidence](installed-evidence.md) — observations from the Ubuntu 26.04 development host;
- [behavior evidence](behavior-evidence.md) — UI, MCP, semantic-action and negative behavior;
- [known limitations](known-limitations.md) — unsupported and still-unverified scope.

The evidence set describes a development candidate, not a completed release.
Lintian and the final development-host installation now pass. The remaining
stop conditions are a frozen exact source SHA with a clean tree, final-real-
binary reproducibility, a fresh GNOME Shell process proving the installed GJS
module rather than its cached predecessor, and full clean Ubuntu 26.04 GNOME 50
Wayland VM acceptance. Isolated dpkg-root and development-host results must not
be cited as that clean-image proof.

See the [normative acceptance map](../../product/acceptance.md), [release gate](../../testing/release-gates.md), and [capability manifest](../../platforms/platform-capabilities.toml).
