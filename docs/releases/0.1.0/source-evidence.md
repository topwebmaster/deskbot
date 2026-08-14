# Source evidence

Status: integrated development candidate and native build verified; ready for
open-source GitHub publication under Apache-2.0. Standard `.git` repository
structure, GitHub Actions workflows, issue templates, and governance files
are verified.

Verified through 2026-08-14:

- real Linux AT-SPI transport, PID-scoped discovery, bounded snapshots,
  protected-value handling and killable semantic worker are implemented;
- the AT-SPI suite passed 41 tests with one live-only test ignored; the separate
  security contract target passed 4/4;
- `deskbot-core` passed 18 tests, protocol/framing 6, MCP 5, fake platform 1,
  GNOME platform adapter 19, GNOME static Python contracts 6, and daemon 36
  with two live-only tests ignored;
- UI source contracts passed 12/12;
- UI TypeScript and Vite production build passed;
- native Tauri compilation and optimized linking passed after installing the
  Ubuntu development libraries and adding the required application icon;
- rendered browser navigation, RU/EN switch and no horizontal overflow passed at 1280x800, 820x1180 and 390x844;
- package static/layout/reproducibility contracts passed 4/4, and the same assembler then
  produced a package containing the real release binaries;
- MCP stdio smoke returned initialize and the additive seven-tool registry with
  JSON-RPC-only stdout;
- the installed-application catalog contract, bounded portable normalization,
  GIO `should_show` enumeration, model-selected-scope rejection, session gate,
  and wire redaction tests passed; a host GIO dispatch smoke also passed;
- documentation contract script passed.

The integrated runtime now includes exact operation-bound refs, persistent
control-plane inventory consent, peer-PID rate buckets, 16-per-peer/64-global
wait bounds, MCP cancellation forwarding, launch/idempotency coalescing,
fail-closed audit rotation, worker/cache isolation contracts, effective-UID
trust, runtime-directory validation and bounded partial-frame handling.

Not verified: a clean source tree/frozen release SHA, standard `.git`
interoperability, clean target VM, final-real-binary reproducibility,
or full release acceptance. Real daemon/control integration, installed
GNOME/Wayland, native and deterministic XWayland Calculator semantics, and the
honest unsupported Snap Firefox probe are recorded separately in
`installed-evidence.md`, `behavior-evidence.md`, and the dated GNOME evidence.
