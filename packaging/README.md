# Packaging inputs

`build-deb.sh` assembles one Debian package from release binaries produced at
the same source revision. It does not build or download dependencies. Required
inputs are the Tauri GUI binary, `deskbotd`, `deskbot-mcp`, and the built GNOME
extension directory containing `metadata.json`.

The package layout is fixed:

```text
/usr/bin/deskbot
/usr/bin/deskbot-mcp
/usr/libexec/deskbotd
/usr/lib/systemd/user/deskbotd.service
/usr/lib/systemd/user/deskbot-identity.service
/usr/share/applications/dev.deskbot.Desktop.desktop
/usr/share/gnome-shell/extensions/deskbot@deskbot/
/usr/share/doc/deskbot/
```

Maintainer scripts are intentionally inert. They must not call `systemctl
--user`, `gnome-extensions`, `gsettings`, or any user D-Bus API. First-run
enablement belongs to the local control panel and requires explicit consent.

`deskbot-identity.service` is a separate opt-in user unit for the daemon's
read-only `identity-helper` mode. The helper creates
`$XDG_RUNTIME_DIR/deskbot-identity.sock` itself with the service `UMask=0077`;
there is deliberately no systemd `.socket` unit and therefore no implicit
socket activation.
