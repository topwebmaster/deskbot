---
title: Configuration v1
status: normative
version: 1
---

# Configuration

The config is `$XDG_CONFIG_HOME/deskbot/config.toml` (fallback
`~/.config/deskbot/config.toml`). Directory mode is `0700`; file mode is `0600`;
both must be regular objects owned by the effective UID. Reads open the file
with `O_NOFOLLOW` and validate the opened descriptor again. Writes create a
random same-directory temporary file exclusively (`create_new`, so an existing
file or symlink is rejected), set `0600`, write and file-`fsync`, atomically
rename, then directory-`fsync`.

Unknown fields and versions other than 1 invalidate the complete config. A
missing file is a valid empty allowlist with inventory disclosure disabled.
The current machine-readable representation is TOML:

```toml
version = 1
disclose_installed_applications = false

[[applications]]
alias = "calculator"
executable = "/usr/bin/gnome-calculator"
desktop_id = "org.gnome.Calculator.desktop"
launch_desktop_id = "org.gnome.Calculator.desktop"
permissions = ["read", "act", "launch"]
```

Aliases match `[a-z0-9][a-z0-9_-]{0,63}` and are unique. All supplied selectors
are ANDed. `read` or `act` requires executable, Snap, or Flatpak identity;
desktop ID, GTK app ID, and WM class alone are insufficient. `act` implies
`read`. Launch resolves a configured desktop ID only through GIO.

Invalid configuration increments policy epoch, cancels waits, invalidates refs,
and closes model-plane with `CONFIG_INVALID`; the old policy is not retained.
Control-plane status remains available so the user can repair the file. A
control write validates the entire replacement before publishing it.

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

`get_inventory_consent` accepts no parameters and returns camel-case
`{"enabled":false,"scope":"authorized_only"}`. `set_inventory_consent`
accepts exactly `{"enabled":<boolean>}`. The value is persisted in
`disclose_installed_applications`; it is separate from all application
permissions. Consent change or revocation atomically increments `policy_epoch`,
invalidates accessibility refs/waits, publishes the new scope, and only then
acknowledges the control response.

Changing the default to installed inventory, expanding disclosed metadata, or
coupling catalog visibility to new authority is a security-boundary change and
requires an RFC and new negative evidence.

For migration from early development packages, an operator may inject an
already-made consent decision into the daemon process with the exact value
`DESKBOT_DISCLOSE_INSTALLED_APPLICATIONS=1`. Missing values and every other
spelling select `authorized_only`. Once the TOML field is present, the persisted
value takes precedence, including explicit `false`; the environment cannot
override it. The variable cannot override lock state, policy, or launch
permission and is not part of the MCP contract. The packaged user unit does not
set it by default. New UI flows use the control method and TOML field rather
than creating a systemd environment drop-in.

Privacy classification: aliases and selectors are local control-plane security
configuration. Executable and sandbox identities never enter MCP. Config
writes do not include accessibility text, protected values, launch arguments,
URIs, environment, or native window handles.
