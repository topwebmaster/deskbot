## Description

Please provide a summary of the changes and the related issue/motivation.

Fixes # (issue)

## Type of change

- [ ] Bug fix (non-breaking change which fixes an issue)
- [ ] New feature (non-breaking change which adds functionality)
- [ ] Breaking change (fix or feature that would cause existing functionality to not work as expected)
- [ ] Documentation update
- [ ] Platform / Integration improvement

## Security Checklist

- [ ] No synthetic raw input (keystrokes/pointer coordinates) injected into the display server.
- [ ] Fail-closed behavior maintained on session lock / missing verification.
- [ ] No native handles, D-Bus bus addresses, or private tokens leaked outside platform boundary.
- [ ] Sensitive/password fields redacted from LLM context and audit journals.

## Testing & Quality Checklist

- [ ] `cargo fmt --all -- --check` passes
- [ ] `cargo clippy --workspace --all-targets --exclude deskbot-desktop` passes without warnings
- [ ] `cargo test --workspace --exclude deskbot-desktop` passes
- [ ] `cd ui && pnpm test && pnpm build` passes
- [ ] `sh scripts/check-docs.sh` passes
- [ ] `sh tests/package/run-static.sh` passes
- [ ] Conformance & documentation updated if adding/modifying public contracts
