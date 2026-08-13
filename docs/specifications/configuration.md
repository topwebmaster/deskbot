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

## Application catalog disclosure

The server-side application catalog scope defaults to `authorized_only`. In
that scope `deskbot_list_applications` discloses only user-visible GIO entries
whose desktop ID is already mapped by exactly one active policy rule granting
`launch`. The desktop ID is used only as an internal join key and is not
returned. An empty list is a valid fail-closed result.

Changing the scope to `installed_inventory` requires a separate, explicit user
consent through the control plane. It permits read-only disclosure of bounded
display metadata for all user-visible GIO/XDG desktop entries. It does not
grant `launch`, `read`, `act`, focus, accessibility traversal, or hidden-entry
access. The model cannot choose or widen the scope in tool arguments.

Consent revocation atomically returns the scope to `authorized_only` and
increments `policy_epoch` before the control response acknowledges success.
Changing the default to installed inventory, expanding disclosed metadata, or
coupling catalog visibility to new authority is a security-boundary change and
requires an RFC and new negative evidence.

During the current development integration, before the control-panel toggle is
wired, an operator may inject that already-made consent decision into the
daemon process with the exact environment value
`DESKBOT_DISCLOSE_INSTALLED_APPLICATIONS=1`. Missing values and every other
spelling select `authorized_only`. This variable cannot override lock state,
policy, or launch permission and is not part of the MCP contract. The packaged
user unit does not set it by default.
