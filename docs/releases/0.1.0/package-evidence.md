# Package evidence

Status: real local package assembled and inspected; clean-system installation
and live GNOME acceptance remain pending.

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

Artifact:

```text
dist-packages/deskbot_0.1.0_amd64.deb
size: 2,640,284 bytes
sha256: ce25857d19d5424f7101031521ece2f4a5580e8058a6c58460f667cfb066d67e
```

The package was not installed into the build host because a package build is
not permission to mutate the host package database. `lintian` was not installed,
so lintian output is not claimed. This artifact is a development candidate, not
release evidence from one frozen exact source SHA or a clean target VM.
