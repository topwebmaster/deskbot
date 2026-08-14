---
title: Deskbot v0.1 release gates
status: normative
version: 0.1.0
---

# Release gates

Release is sequential: freeze one exact source SHA, run source/docs checks,
build once from that SHA, inspect the package, exercise isolated package
lifecycle, install that exact artifact into a clean target image, run live
desktop/MCP/security acceptance, and capture separate evidence. A fix creates a
new release candidate and repeats the changed gate and every dependent gate.

## Evidence tiers

| Tier | Proves | Does not prove |
|---|---|---|
| Source | contracts compile and negative/unit/integration suites pass | installed paths, dependencies, GNOME lifecycle |
| Package | `.deb` layout, metadata, modes, reproducibility and maintainer-script policy | that target dependencies or desktop session work |
| Isolated dpkg root | install/upgrade/remove/reinstall state machine and preservation policy | a booted Ubuntu/GNOME image; dependencies are forced for this harness |
| Development-host installed | exact artifact works in the current real session | clean-image behavior or absence of host-state influence |
| Clean target VM | Ubuntu 26.04 amd64, GNOME 50 Wayland acceptance from a known image | broader platforms/versions |

No lower tier may be relabelled as a higher tier. `skipped`, `ignored`, missing
tooling, or an environment mismatch cannot promote a capability to `supported`.

## G0 — source freeze and traceability

- Record alternate or standard Git object store, exact commit SHA, dirty status,
  Rust/Node/toolchain versions and `SOURCE_DATE_EPOCH`.
- Every requirement in `product/requirements.md` has exactly one row in
  `product/acceptance.md`; every supported capability has a passing evidence ID.
- Machine-readable schema and error/capability registries match implementation.
- Record uncommitted source as a blocker; a package built from a dirty tree is a
  development candidate, never a frozen release artifact.

## G1 — source, docs, and portable conformance

Required commands from repository root:

```bash
sh scripts/check-docs.sh
cargo test --workspace --exclude deskbot-desktop -- --test-threads=1
node --test tests/ui/ui-structure.test.mjs
node tests/ui/rendered-e2e.mjs
python3 -m unittest discover -s tests/gnome -p 'test_*.py'
```

The Rust release report records each crate separately so ignored live-only
tests cannot be hidden in an aggregate count. Security worker shell fixtures use
one test thread to avoid host-scheduling flakiness. Rendered UI evidence must
cover desktop 1280x800, tablet 820x1180, and phone 390x844 with navigation,
RU/EN, console-error, and horizontal-overflow assertions.

## G2 — package build and inspection

Build the React bundle and four release ELF entrypoints, then call
`packaging/build-deb.sh` once. Record artifact path, byte size and SHA-256.

Required checks:

```bash
sh tests/package/run-static.sh
dpkg-deb --info dist/deskbot_0.1.0_amd64.deb
dpkg-deb --contents dist/deskbot_0.1.0_amd64.deb
lintian dist/deskbot_0.1.0_amd64.deb
```

Inspect `/usr/bin/deskbot`, `/usr/bin/deskbot-mcp`, daemon/worker libexec paths,
GNOME extension, user unit, desktop entry, icons, manuals, docs, maintainer
scripts, dependency bounds, owner/modes, and MCP stdout purity. Missing lintian
is a failed release gate, not a passing result with a footnote.

Rebuild twice with the same exact inputs and `SOURCE_DATE_EPOCH`; differing
SHA-256 values block release. Fixture reproducibility is useful source evidence
but the final four real binaries must also reproduce from the frozen SHA.

## G3 — package lifecycle

Run `tests/package/package-lifecycle.sh` as root only against its disposable
explicit dpkg root. It exercises install, upgrade, remove and reinstall and
proves per-user config/audit fixtures survive removal. `--force-depends` and
script-chrootless make this a lifecycle test, not a clean Ubuntu installation.

Then install the exact candidate normally in a clean Ubuntu 26.04 amd64 GNOME
50 Wayland VM. Prove package installation does not contact the user bus and does
not enable service, extension or accessibility. After explicit UI consent,
prove integration state and package paths; repeat upgrade, remove, reinstall,
and verify retained user state.

## G4 — live GNOME/platform acceptance

In the clean graphical session run:

```bash
python3 tests/gnome/live_extension_lifecycle_e2e.py
python3 tests/gnome/live_extension_events_e2e.py
python3 tests/gnome/live_xwayland_calculator_e2e.py
python3 tests/gnome/live_snap_firefox_probe.py
```

Also run a native-Wayland GTK Calculator path and installed panel. Provider
loss/reconnect must change epoch and stale handles/refs must fail. Disable/enable
proves owner lifecycle but is not proof that GNOME Shell re-evaluated an already
cached JavaScript module; source-reload evidence requires a Shell process that
started after the candidate package was installed.

Snap Firefox is an honest stable unsupported result when its AT-SPI tree cannot
be verified. The XWayland claim remains fixture-scoped unless additional
applications receive their own evidence IDs.

## G5 — model/security acceptance

- MCP `initialize`, seven-tool `tools/list`, pure stdout and installed socket
  connection.
- List → snapshot → exact semantic action → new generation on native GTK and
  deterministic XWayland Calculator; stale generation proves no second effect.
- `set_text`, `clear`, and `select` each run against disposable semantic
  fixtures; no coordinate/XTest/libei fallback exists.
- Unknown/blocked/weak/revoked targets have indistinguishable result fields.
- Lock, unknown lock source, provider loss, policy change and cancellation close
  in-flight snapshot/action/launch/wait and invalidate old refs.
- Wrong UID, malformed/oversized/partial/slow frames, rate classes, 16-per-peer
  and 64-global waits, idempotent retry and post-dispatch uncertainty.
- Protected sentinel scan across MCP, audit (including rotations), stderr,
  journald, GUI diagnostics, crash output and evidence.
- Audit disk-full/symlink/malformed/rotation failures; intent failure prevents
  dispatch and outcome failure returns an operation ID.

A real screen lock is not run unattended in the user's active session. Use a
disposable nested/VM session whose controller can recover it.

## G6 — UI and installed operations

Prove current health, explicit integration consent, allowlist CRUD/immediate
revocation, installed-inventory consent/revocation, connections, rotated audit
tail, RU/EN, hide-on-close, single-instance recovery, tray-absent degradation,
strict CSP/external-navigation blocking, and installed entrypoint behavior.
Browser source rendering is required but cannot replace the installed WebView.

## Current v0.1 candidate status

As of 2026-08-14, source suites, rendered UI, package static/reproducibility
fixtures, lintian, isolated dpkg-root lifecycle, final development-host install,
native Wayland and deterministic XWayland Calculator semantic/stale paths,
installed consent/MCP/settings smoke, and the Snap Firefox unsupported probe
have evidence. Release remains blocked on a frozen exact source SHA,
final-real-binary reproducibility, fresh-shell evaluation of the packaged GJS
module, and the complete clean Ubuntu 26.04 GNOME 50 VM gates above. The current
package remains a development candidate until all four are closed.
