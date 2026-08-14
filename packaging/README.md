# Packaging inputs

`build-deb.sh` assembles one Debian package from release binaries produced at
the same source revision. It does not build or download dependencies. Required
inputs are the Tauri GUI binary, `deskbotd`, `deskbot-mcp`, the isolated
`deskbot-atspi-worker`, and the built GNOME
extension directory containing `metadata.json`.

The package layout is fixed:

```text
/usr/bin/deskbot
/usr/bin/deskbot-mcp
/usr/libexec/deskbotd
/usr/libexec/deskbot-atspi-worker
/usr/lib/systemd/user/deskbotd.service
/usr/share/applications/dev.deskbot.Desktop.desktop
/usr/share/gnome-shell/extensions/deskbot@deskbot/
/usr/share/doc/deskbot/
```

Maintainer scripts are intentionally inert. They must not call `systemctl
--user`, `gnome-extensions`, `gsettings`, or any user D-Bus API. First-run
enablement belongs to the local control panel and requires explicit consent.
