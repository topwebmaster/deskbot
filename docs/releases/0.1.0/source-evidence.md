# Source evidence

Status: Phase 0/1 source skeleton and native build verified, release incomplete. Because the
workspace reserves a read-only placeholder `.git`, source history is stored in
the local alternate object store `.deskbot-git`. The baseline commit before this
evidence amendment was `27aa96c0ed2094464720717c7aa63fe4e662a0f4`; the final
evidence commit is obtained with
`git --git-dir=.deskbot-git --work-tree=. rev-parse HEAD`.

Verified on 2026-08-13:

- portable Rust workspace excluding native Tauri: 46 unit/contract tests passed;
- GNOME extension static contract: 3 tests passed; JSON, XML and JavaScript parsed;
- UI source contracts: 4 tests passed;
- UI TypeScript and Vite production build passed;
- native Tauri compilation and optimized linking passed after installing the
  Ubuntu development libraries and adding the required application icon;
- rendered browser navigation, RU/EN switch and no horizontal overflow passed at 1280x800, 820x1180 and 390x844;
- package lifecycle/static layout: 3 tests passed, and the same assembler then
  produced a package containing the real release binaries;
- MCP stdio smoke returned initialize and the additive seven-tool registry with
  JSON-RPC-only stdout;
- the installed-application catalog contract, bounded portable normalization,
  GIO `should_show` enumeration, model-selected-scope rejection, session gate,
  and wire redaction tests passed; a host GIO dispatch smoke also passed;
- documentation contract script passed.

An independent security review then caused the following contract fixes before
real dispatch is connected: invoke no longer accepts provider action names;
runtime MCP inputs reject forbidden fields; refs must match the authorized
window; audit errors distinguish pre-dispatch intent from post-dispatch outcome;
IPC uses effective-UID trust, validates runtime-directory ownership/mode, limits
connections/requests, and times out partial frames.

Not verified: standard `.git` interoperability, real AT-SPI transport/process kill,
daemon orchestration, control socket integration, installed system,
live GNOME/Wayland, XWayland, Snap Firefox, lintian, reproducibility from a frozen
exact SHA, or release acceptance. Native linking and local real-package assembly
are verified separately in `package-evidence.md`.
