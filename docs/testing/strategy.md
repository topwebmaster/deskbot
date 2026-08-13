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
