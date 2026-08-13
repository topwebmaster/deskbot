# Source evidence

Status: Phase 0/1 source skeleton verified, release incomplete. Exact SHA is
unavailable because the workspace provides no readable Git repository/HEAD and
its placeholder `.git` path is read-only, so a baseline cannot be initialized.

Verified on 2026-08-13:

- portable Rust workspace excluding native Tauri: 46 unit/contract tests passed;
- GNOME extension static contract: 3 tests passed; JSON, XML and JavaScript parsed;
- UI source contracts: 4 tests passed;
- UI TypeScript and Vite production build passed;
- rendered browser navigation, RU/EN switch and no horizontal overflow passed at 1280x800, 820x1180 and 390x844;
- package lifecycle/static layout: 3 tests passed;
- MCP stdio smoke returned initialize and exactly six tools with JSON-RPC-only stdout;
- documentation contract script passed.

An independent security review then caused the following contract fixes before
real dispatch is connected: invoke no longer accepts provider action names;
runtime MCP inputs reject forbidden fields; refs must match the authorized
window; audit errors distinguish pre-dispatch intent from post-dispatch outcome;
IPC uses effective-UID trust, validates runtime-directory ownership/mode, limits
connections/requests, and times out partial frames.

Not verified: writable Git baseline/commit, real AT-SPI transport/process kill,
daemon orchestration, control socket integration, native Tauri link, real package,
installed system, live GNOME/Wayland, XWayland, Snap Firefox, or release acceptance.
