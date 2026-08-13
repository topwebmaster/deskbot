# Installation

Installation must not enable the service, extension, or accessibility setting.
The user opens Deskbot and explicitly consents to each integration. Enablement
may return enabled, already enabled, requires logout, requires restart, or manual
steps required. Package scripts never contact a user D-Bus session.

## First run

The panel initially reports each component independently. `unavailable` is not
converted to success merely because a binary or file exists. When the user
selects **Enable integration**, the control daemon performs only the typed,
documented onboarding operations and returns one enum outcome. The frontend
must show the returned detail and refresh health before claiming readiness.

The read-only identity helper is an independent consent item. When enabled,
the control plane enables and starts `deskbot-identity.service`; it must not be
started by package scripts or socket activation. Its runtime endpoint is
`$XDG_RUNTIME_DIR/deskbot-identity.sock`, created by the helper with permissions
limited to the current user. Disabling the integration stops and disables the
unit; absence of the socket while disabled is expected and must not be repaired
by widening permissions or adding a `.socket` unit.

Extensions installed through extensions.gnome.org usually activate without a
logout. A previously unknown extension installed locally into the system data
directory after GNOME Shell 50 started is not rediscovered by that running
Shell, and GNOME 50 provides no supported local reload operation. Only this
case requires starting a new Shell/session before enablement. The panel must
not generalize that limitation to every extension install or offer an unsafe
Wayland Shell restart shortcut.

## Removal

Package removal does not delete `$XDG_CONFIG_HOME/deskbot` or
`$XDG_STATE_HOME/deskbot`. It also does not attempt to contact a possibly absent
user session. Documentation must tell the user how to remove retained data
manually, but automated release tests must use disposable test accounts rather
than deleting broad home-directory paths.

## Troubleshooting evidence

Report source, package, installed state, and live behavior separately. Useful
diagnostics include package manifest and checksum, user-unit state, extension
presence/owner epoch, accessibility state, socket owner/mode, and redacted
daemon health. Do not include accessibility text, protected inputs, or full
audit files in support bundles.
