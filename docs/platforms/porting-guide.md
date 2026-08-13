# Porting guide

1. Implement every `deskbot-platform` trait without importing the adapter into core.
2. Keep native handles private and epoch-scoped.
3. Publish precise capabilities for one OS/compositor/version tuple.
4. Provide authoritative binding or a unique, verified fallback; otherwise fail.
5. Pass platform, identity, lock, reconnect, focus verification, and unsupported-path conformance tests.
6. Add install, lifecycle, limitations, and evidence documentation.

No changes to MCP, policy, references, accessibility snapshot types, or UI domain
model are permitted merely to accommodate a new backend. A needed change starts
as an RFC and must preserve existing adapters.

