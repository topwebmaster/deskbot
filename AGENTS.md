# Deskbot agent ownership

All public contracts are owned by the root integrator. Changes to the workspace
manifest, lockfiles, `deskbot-protocol`, `deskbot-platform`, IPC schemas, error
registry, or generated bindings require root integration.

Exclusive implementation areas:

- GNOME: `extension/`, `crates/deskbot-platform-gnome/`, `tests/gnome/`,
  `docs/platforms/gnome-50/`.
- Security/runtime: `crates/deskbot-core/`, `crates/deskbot-atspi/`,
  `tests/security/`, `docs/security/`.
- Delivery/UI: `src-tauri/`, `ui/`, `packaging/`, `tests/ui/`, `tests/package/`,
  delivery, packaging, and operations documentation.

Every slice includes its contract, implementation, negative tests,
documentation, limitations, and reproducible verification commands. Never
introduce synthetic input, expose native handles outside the platform boundary,
or reveal blocked/protected metadata.

