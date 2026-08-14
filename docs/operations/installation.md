# Installation

Installation must not enable the service, extension, or accessibility setting.
The user opens Deskbot and explicitly consents to each integration. Enablement
may return enabled, already enabled, requires logout, requires restart, or manual
steps required. Package scripts never contact a user D-Bus session.

## First run

The panel initially reports each component independently. `unavailable` is not
converted to success merely because a binary or file exists. When the user
selects **Enable integration**, the packaged Linux/GNOME control adapter runs
only these fixed operations, with no command, argument, path, URI, environment,
or shell text accepted from the WebView:

```text
/usr/bin/systemctl --user enable --now deskbotd.service
/usr/bin/gnome-extensions enable deskbot@deskbot
/usr/bin/gsettings set org.gnome.desktop.interface toolkit-accessibility true
```

This local bootstrap is necessary when the daemon control socket does not exist
yet. Every component is queried again. The operation returns `enabled`,
`already_enabled`, `requires_restart`, or `manual_steps_required`; command and
verification failures remain errors. The frontend displays the result and
refreshes daemon health before claiming readiness.

Extensions installed through extensions.gnome.org usually activate without a
logout. A previously unknown extension installed locally into the system data
directory after GNOME Shell 50 started is not rediscovered by that running
Shell, and GNOME 50 provides no supported local reload operation. Only this
case requires starting a new Shell/session before enablement. The panel must
not generalize that limitation to every extension install or offer an unsafe
Wayland Shell restart shortcut.

## Installed-application visibility

The **Permissions** screen contains a separate switch named **Show installed
applications to the LLM**. It is off by default. When off, the application-list
tool returns only catalog entries associated with an explicit launch rule.
When on, the tool may return bounded display names and descriptions for all
user-visible GIO applications. The switch does not grant launch, read, focus,
or actions.

The panel reads current consent from the daemon before enabling the control and
accepts only the daemon's confirmed post-write state. A connection failure is
shown as a failure, not an empty/off value. Turning the switch off publishes
the restrictive scope immediately; no daemon restart or systemd environment
override is part of the normal workflow.

## Removal

Package removal does not delete `$XDG_CONFIG_HOME/deskbot` or
`$XDG_STATE_HOME/deskbot`. It also does not attempt to contact a possibly absent
user session. Documentation must tell the user how to remove retained data
manually, but automated release tests must use disposable test accounts rather
than deleting broad home-directory paths.

Retained data locations are:

```text
$XDG_CONFIG_HOME/deskbot          (fallback: ~/.config/deskbot)
$XDG_STATE_HOME/deskbot           (fallback: ~/.local/state/deskbot)
```

Resolve these variables to explicit paths and inspect them before manual
deletion. Never pass an unset variable, `$HOME`, `~`, or another broad
directory to a recursive delete command.

## Troubleshooting evidence

Report source, package, installed state, and live behavior separately. Useful
diagnostics include package manifest and checksum, user-unit state, extension
presence/owner epoch, accessibility state, socket owner/mode, and redacted
daemon health. Do not include accessibility text, protected inputs, or full
audit files in support bundles.
