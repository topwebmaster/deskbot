---
title: Configuration v1
status: normative
version: 1
---

# Configuration

The config is `$XDG_CONFIG_HOME/deskbot/config.toml` (fallback
`~/.config/deskbot/config.toml`). Directory mode is `0700`; file mode is `0600`.
Writes use a same-directory no-follow temporary file, file `fsync`, atomic
rename, then directory `fsync`.

Aliases match `[a-z0-9][a-z0-9_-]{0,63}` and are unique. All supplied selectors
are ANDed. `read` or `act` requires executable, Snap, or Flatpak identity;
desktop ID, GTK app ID, and WM class alone are insufficient. `act` implies
`read`. Launch resolves a configured desktop ID only through GIO.

Invalid configuration increments policy epoch, cancels waits, invalidates refs,
and closes model-plane with `CONFIG_INVALID`; the old policy is not retained.

