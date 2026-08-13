# Portable core

Portable crates depend on normalized window records, identity evidence,
capability IDs, and semantic accessibility operations. They do not import GJS,
Mutter, GNOME D-Bus names, native window IDs, or platform command names.

The Rust SPI is source-level. Binary ABI stability is not promised. Schema and
MCP compatibility are governed separately by ADR-0012.

