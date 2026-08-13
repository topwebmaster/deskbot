# Trust and component boundaries

1. MCP parses untrusted model input and sends typed requests to the agent socket.
2. Agent IPC authenticates the peer UID and enforces framing, deadlines, rates, and concurrency.
3. Core authorizes identity evidence before accessibility binding.
4. The platform binder fails closed on unsupported or ambiguous mappings.
5. Killable AT-SPI workers contain hung or hostile accessibility providers.
6. Audit persistence succeeds before side effects dispatch.
7. Control IPC is separate because administrative status must never leak through model-plane errors.

The same-UID boundary prevents access by other Unix users. It is not a sandbox
against root or a malicious process already running as the Deskbot user.

