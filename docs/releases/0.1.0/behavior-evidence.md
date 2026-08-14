# Behavior evidence

Development-host behavior evidence is now available. Fake provider, security
domain, MCP protocol and GNOME adapter tests pass. The rendered panel navigated
all four screens, switched RU/EN, produced no console errors and had no
horizontal overflow at 1280x800, 820x1180 and 390x844. The first phone run
found a 402px overflow at a 390px viewport; the navigation grid was corrected
and the complete run then passed. Screenshots are available at
`/tmp/deskbot-ui-{desktop,tablet,phone}.png` and remain ephemeral evidence.

On the installed development host, the daemon and GNOME extension were active,
the control socket returned five current `ready` components, the panel launched
as one recoverable settings window, and a second launch reused it. The public
window inventory remained policy-filtered.

The installed MCP smoke also completed `initialize`, observed seven tools,
listed the consented application catalog, launched Calculator by allowlisted
alias through GIO, observed exactly one authorized window, verified focus,
matched `deskbot_wait` on actual focus, and obtained a bounded snapshot. The
harness refused pre-existing Calculator processes and terminated only the exact
PID/executable it launched. This smoke was rerun against the final installed
development candidate and passed with tool count 7 and catalog count 167. Its
exact package digest is kept in the external `.deb.sha256` sidecar to avoid a
self-referential digest inside packaged documentation.

Real installed semantic-action evidence was recorded on 2026-08-14 against
separate disposable native Wayland and deterministic XWayland Calculators:

- MCP `initialize` and the seven-tool registry succeeded over stdio;
- each allowlisted window appeared as `calculator` with its required `wayland`
  or `xwayland` backend;
- PID-scoped AT-SPI discovery ignored only applications proven to have a
  different PID while preserving fail-closed ambiguity for same/unknown PID;
- `deskbot_get_state` returned `complete=true`, `truncated=false` and a unique
  button named `7` with an exact operation-bound `invoke` reference;
- the killable worker revalidated target ancestry and action identity, then
  returned a confirmed operation ID;
- native Wayland advanced generation 6 → 8 and observed the result textbox
  change from absent to `7`; XWayland advanced generation 2 → 4 and observed
  the same semantic result;
- each old generation/reference was rejected as `STALE_SNAPSHOT`; native final
  generation 9 and XWayland final generation 5 both remained `7`, not `77`;
- the durable audit contained an `intent`/`succeeded` pair for the confirmed
  action and an `intent`/`failed` pair for the stale negative, without node
  content, opaque references or text payloads;
- the fixture was terminated only after its `/proc` executable and start-time
  still matched the process started by the harness.

The installed settings process/window was also verified: all five health
components were `ready`, and a second `/usr/bin/deskbot` launch retained one
PID/window rather than opening another process or blank window.

The current source closeout passed 41 AT-SPI tests with one explicitly ignored
live-only test and four security contracts. UI source contracts passed 12/12;
the rendered desktop/tablet/phone run passed; package static contracts passed
4/4. Separate dated GNOME evidence records both Calculator semantic paths and
the Snap Firefox unsupported probe. Lintian, final development-host install,
consent off/on/restore, MCP smoke and isolated lifecycle passed. A frozen source
SHA, final-real-binary reproducibility, fresh-shell GJS evaluation, clean target
VM and full release acceptance remain pending.
