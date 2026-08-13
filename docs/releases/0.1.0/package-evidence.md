# Package evidence

Status: real local package assembled, inspected, and installed on the development
Ubuntu 26.04 host; clean-image and full live GNOME acceptance remain pending.

Verified on Ubuntu 26.04 amd64 on 2026-08-13:

- the React/TypeScript production bundle completed successfully (40 modules,
  203.37 KiB JavaScript before gzip);
- `cargo +stable build --release -p deskbot-desktop -p deskbotd -p deskbot-mcp`
  completed successfully against WebKitGTK 4.1 and GTK 3;
- `packaging/build-deb.sh` assembled the three real release binaries, GNOME 50
  extension, desktop entry, user unit, maintainer scripts and documentation;
- `dpkg-deb --info` and `dpkg-deb --contents` parsed the package and showed the
  expected executable and data-file modes;
- the package lifecycle/static suite passed 3/3;
- an extracted packaged `/usr/bin/deskbot-mcp` completed the JSON-RPC
  `initialize` handshake with stdout remaining protocol-only;
- after adding installed-application discovery, the package was rebuilt and
  its extracted MCP entrypoint advertised the additive seven-tool registry,
  including `deskbot_list_applications`;
- `ldd` resolved all native dependencies of the GUI binary on the build host.

Final development-host artifact after the status UI, RGBA icon, settings
lifecycle, control IPC, and phone overflow fix:

```text
dist/deskbot_0.1.0_amd64.deb
size: 3,996,748 bytes
sha256: b43fab5ecc4241a4bf9a0eb6a77fb4dce9d748ad9324977e0f6ccd841aa7ccba
```

This exact rebuilt artifact includes the two-source GNOME/logind session gate,
the five-component control status and the hicolor PNG/SVG assets. `dpkg-deb`
showed the three executable entrypoints, GNOME extension, user unit, desktop
entry and both icon formats with the expected modes. The final package was
reinstalled on the development host through PolicyKit/apt with administrator
authorization. The package was previously
installed and then reinstalled after installed-service testing
identified three user-manager-incompatible hardening directives. The installed
unit retains the hardening controls verified on this host and starts successfully.
`lintian` was not installed, so lintian output is not claimed. This artifact is
a development candidate, not evidence from a clean target VM or a frozen release
SHA. The installed `/usr/libexec/deskbotd` SHA-256 matches the release binary
used to assemble the artifact.
