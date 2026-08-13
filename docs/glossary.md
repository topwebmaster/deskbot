# Glossary

- **Agent plane**: model-visible IPC surface. It never returns blocked targets.
- **Control plane**: user-visible administrative surface; it may report `BLOCKED`.
- **Epoch**: lifecycle counter whose change invalidates dependent state.
- **Generation**: accessibility snapshot version within all enclosing epochs.
- **Native handle**: adapter-local opaque window identifier; never a public ID.
- **Protected node**: password or accessibility-protected object whose value is never read or logged.
- **Semantic action**: an operation published by AT-SPI, without coordinate or synthetic input.

