# Test strategy

Tests are layered into pure contract tests, fake-provider integration, security
negative tests, GNOME nested/live tests, UI browser tests, package lifecycle,
and installed acceptance. Skips do not support capability claims. Every test has
a stable ID referenced by `product/acceptance.md`.

The normative ID registry is the Test ID column of
[`product/acceptance.md`](../product/acceptance.md). Platform scenarios are
enumerated in the [porting guide](../platforms/porting-guide.md) and GNOME static
tests in `tests/gnome`; security scenarios live in `tests/security`. A test name
without a registry row cannot promote a capability to supported.

Application catalog uses `DB-APPINV-001` for the positive GIO/XDG contract and
`DB-APPINV-010` for its security-negative matrix. The positive test proves the
no-argument schema, default `authorized_only` filtering, explicit-consent
`installed_inventory`, deterministic sorting and desktop-ID deduplication,
256-item/4096-byte bounds, truthful `complete`, safe localized fields, and exact
optional launch-alias projection. The negative test proves that model arguments
cannot select scope, revocation is immediate, hidden entries remain absent,
ambiguous launch mappings fail closed, malicious display text remains data, and
desktop IDs/commands/paths/argv/URI/environment/actions/categories/icons/raw
entry metadata are absent from MCP, audit, stderr, journald, GUI diagnostics,
and release evidence. Filesystem, process, window, or package-manager fallback
is a test failure. These IDs stay `planned` in acceptance traceability until
implementation and target-environment runs exist.
