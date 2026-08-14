# Backend template

Copy this outline into `docs/platforms/<adapter>/README.md`. Every bullet needs
a concrete mechanism, failure behavior, test ID, limitation and evidence tier;
“supported by the platform” is not sufficient.

- Target tuple and lifecycle owner
- Window inventory source and event ordering
- Epoch and revision rules
- Native handle representation and non-leak proof
- Identity evidence and provenance
- Authoritative and verified-fallback accessibility binding
- Session lock observation and failure states
- Focus request and verification
- XDG/native launch behavior
- Integration enablement results
- Capability manifest rows, limitations, test IDs, and evidence date

The implementation slice must also include:

- a crate that depends on `deskbot-platform` but is not imported by protocol,
  core, MCP or UI domain types;
- normalized contract fixtures containing no live native handle;
- platform conformance for epoch/revision/reconnect/focus/unknown fields;
- identity spoof/PID reuse and binding ambiguity negatives;
- lock/unknown/provider-loss invalidation;
- install/upgrade/remove/reinstall behavior for its target;
- a machine-readable capability manifest update and generated projection;
- dated source, package, installed and live behavior evidence kept separate.

If a target cannot provide a reliable window inventory, verified focus, lock
observation, or accessibility binding, mark the precise capability unsupported.
Do not weaken MCP, policy, refs, redaction or audit to make the adapter appear
complete.
