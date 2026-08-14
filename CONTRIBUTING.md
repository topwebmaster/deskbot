# Contributing to Botwarden

Thank you for your interest in contributing to Botwarden! We welcome contributions from developers, researchers, and security practitioners.

## Code of Conduct

All contributors and participants are expected to adhere to our [Code of Conduct](CODE_OF_CONDUCT.md). Please read it to ensure a respectful and inclusive environment.

---

## Architectural Invariants & Ownership

Botwarden maintains strict security boundaries and contracts across the entire codebase. When submitting contributions, you must respect the following invariant rules:

1. **No Synthetic Raw Keystrokes or Pointer Events**:
   Never introduce synthetic input injection (such as simulating raw X11/Wayland keyboard presses or mouse clicks). All interactions must be performed semantically via Linux AT-SPI accessibility actions.
2. **Fail-Closed Security Gates**:
   Any operation must fail closed when the session is locked or when window/process identities cannot be verified authoritatively.
3. **No Native Handles Outside Platform Boundary**:
   Native window handles, internal D-Bus addresses, and private object paths must remain encapsulated inside platform adapters.
4. **Public Contracts Ownership**:
   Changes to workspace manifests, `deskbot-protocol`, IPC schemas, or error registries require integration tests and documentation updates.

---

## Development Setup

### Prerequisites

- **Rust**: 1.85+ (Rust 2024 edition support) with `rustfmt` and `clippy`.
- **Node.js**: 20+ and **pnpm** 9+.
- **Python**: 3.10+ (for extension and docs verification scripts).
- **System Libraries (Debian/Ubuntu)**:
  ```bash
  sudo apt install build-essential libgtk-3-dev libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev
  ```

### Building the Project

```bash
# Clone the repository
git clone https://github.com/topwebmaster/botwarden.git
cd botwarden

# Build all Rust crates
cargo build --workspace

# Build the desktop UI
cd ui
pnpm install
pnpm build
cd ..
```

---

## Testing & Quality Gates

Every Pull Request must pass all release gates before merging:

### 1. Rust Code Formatting & Linting
```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --exclude deskbot-desktop
```

### 2. Rust Unit and Integration Tests
```bash
cargo test --workspace --exclude deskbot-desktop
```

### 3. UI Structure and Contracts
```bash
cd ui
pnpm test
pnpm build
cd ..
```

### 4. Documentation Traceability & Schema Integrity
```bash
sh scripts/check-docs.sh
```

### 5. Packaging & Reproducibility Tests
```bash
sh tests/package/run-static.sh
```

### 6. GNOME Extension Contract Tests
```bash
python3 -m unittest discover -s tests/gnome
```

---

## Pull Request Guidelines

1. **Create a Topic Branch**:
   ```bash
   git checkout -b feature/my-improvement
   ```
2. **Follow Commit Conventions**:
   Write clear, concise commit messages in the imperative mood (e.g. `feat: support new accessibility state` or `fix: handle edge case in socket framing`).
3. **Include Tests & Documentation**:
   Every new feature or bug fix must include automated tests and appropriate updates to `docs/` or specifications.
4. **Verify Locally**:
   Ensure all commands in the [Testing & Quality Gates](#testing--quality-gates) section pass cleanly on your machine before pushing.
5. **Open a Pull Request**:
   Fill out the provided PR template on GitHub, detailing the changes made and linking relevant issues.
