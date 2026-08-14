# Package evidence

Status: final development-candidate `.deb` assembled and inspected with
lintian. Its executable payload was installed and verified on the Ubuntu 26.04
development host from the immediately preceding documentation revision. A
clean GNOME VM and frozen source SHA remain pending.

The artifact is emitted at:

```text
dist/deskbot_0.1.0_amd64.deb
dist/deskbot_0.1.0_amd64.deb.sha256
```

The exact byte size and SHA-256 are intentionally recorded in the external
sidecar rather than inside the packaged documentation: embedding the package's
own digest in a file contained by that package would make the digest
self-referential and unstable.

Evidence:

- React/TypeScript production bundle and all four release ELF entrypoints built;
- `packaging/build-deb.sh` staged the GUI, daemon, MCP adapter, isolated AT-SPI
  worker, GNOME 50 extension, user unit, desktop entry, icons, manuals and the
  current documentation/conformance registry;
- `dpkg-deb --info` and `dpkg-deb --contents` parsed the package and confirmed
  declared metadata, paths and executable/data modes;
- package static/layout/reproducibility fixture suite passed 4/4;
- isolated dpkg-root install → upgrade → remove → reinstall lifecycle passed and
  retained config/audit fixtures; this uses the documented isolated harness and
  is not a clean Ubuntu VM;
- `lintian` exited 0 with zero errors; two groff warnings were captured and are
  not hidden, but did not cause lintian failure;
- `dpkg -i` installed the same executable payload on the development host and
  `dpkg -V deskbot` returned clean; the final documentation-only rebuild was
  not reinstalled because the PolicyKit approval transport timed out twice;
- package and installed executable hashes match exactly:

```text
/usr/bin/deskbot                    03eba225a217c72adacb0b5474e4b58774bfeebfcaa9f15d60fed4ef6bb2b4cf
/usr/libexec/deskbotd               78c7201c85d51d7e99062ce30c6db6c79aa5b3b2be8763840e3dabe2fa50f12c
/usr/bin/deskbot-mcp                4c48fd10afa5dc5114dfe0d6ff12ddeb5b97223b23b7189da4e3de18a514599b
/usr/libexec/deskbot-atspi-worker   3c68f3acb47ffa16af4a31f9ea186cc838868a2c8780e2be7976715599637b51
```

The installed worker is executable with mode `0755`. Maintainer-script/source
contracts continue to prove that installation does not silently enable the user
service, GNOME extension or accessibility.

This package is still a development candidate. Three independently staged
packages from the same four real release binaries, extension and documentation
were byte-for-byte identical; this does not prove reproducibility from two
independent clean binary compilations. The working tree is not frozen at an
exact clean source SHA, and no clean Ubuntu 26.04 GNOME 50 VM install is
claimed.
