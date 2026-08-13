# Debian packaging

The release artifact is `deskbot_0.1.0_amd64.deb`. It installs the GUI,
`/usr/libexec/deskbotd`, `/usr/bin/deskbot-mcp`, user unit, desktop file, icon,
GNOME extension, schemas, and documentation. Runtime dependencies are resolved
against Ubuntu 26.04 package names. Package inspection, lintian, clean install,
upgrade, removal, reinstall, modes, and postinst behavior are release gates.

## Assembly model

`packaging/build-deb.sh` consumes four artifacts from one exact source
revision: the Tauri GUI binary, daemon, MCP stdio binary, and built GNOME
extension directory. It validates inputs, stages in a fresh temporary
directory, applies fixed modes, and invokes `dpkg-deb --root-owner-group`.
It never downloads, compiles, or selects artifacts implicitly.

The root release job supplies:

```text
packaging/build-deb.sh 0.1.0 amd64 \
  src-tauri/target/release/deskbot-desktop \
  target/release/deskbotd \
  target/release/deskbot-mcp \
  extension/dist/deskbot@deskbot \
  src-tauri/target/release/bundle/deb
```

The command is illustrative until all release binaries and extension output
exist. A successful staging test is not evidence that the package installed.

## Lifecycle invariants

Maintainer scripts do not contact a user D-Bus session, change GSettings,
enable a systemd user unit, or enable the GNOME extension. They also preserve
user configuration and audit data on removal. Explicit onboarding happens only
after the user opens the panel.

The unit is restricted to Unix sockets and applies process hardening that does
not hide `/proc`, because process identity verification needs it. Changes to
hardening require regression tests for both identity checks and absence of
network listeners.

On the supported Ubuntu 26.04 user manager, `PrivateTmp`,
`ProtectControlGroups`, `ProtectHostname`, and `ProtectKernelTunables` each
create a mount namespace in which `/proc/<pid>/exe` for another desktop process
cannot be resolved. Deskbot deliberately omits those four directives after
explicit operator approval: otherwise strong executable identity and PID-reuse
defence would fail closed for every window. The unit retains `UMask=0077`,
`NoNewPrivileges`, `RestrictAddressFamilies=AF_UNIX`, `LockPersonality`,
`RestrictRealtime`, `RestrictSUIDSGID`, and `SystemCallArchitectures=native`.
This is not a same-UID sandbox claim; socket credentials and file modes remain
cross-user protections.

## Package verification

Static checks:

```text
node --test tests/package/*.test.mjs
sh -n packaging/build-deb.sh packaging/debian/postinst \
  packaging/debian/prerm packaging/debian/postrm
```

Release checks on a clean Ubuntu 26.04 amd64 VM:

1. inspect `dpkg-deb --info` and `dpkg-deb --contents`;
2. run `lintian` and record its version and complete output;
3. install with `sudo apt install ./deskbot_0.1.0_amd64.deb`;
4. confirm the service, extension, and accessibility setting remain disabled;
5. launch the panel and complete explicit onboarding;
6. verify socket modes, package file modes, MCP entrypoint, and live behavior;
7. test upgrade, removal, preserved user data, and reinstall;
8. record artifact SHA-256 separately from source and behavior evidence.

Only the clean-VM run supports an installed-package claim.
