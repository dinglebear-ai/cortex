# install-cortex

This plugin contains the guided `install-cortex` skill and the Cortex HTTP MCP client connection in `.mcp.json`. It guides server, client-only, or host-agent setup through the canonical installer and `cortex setup start`, then verifies authenticated access. Collection capabilities require explicit selection; unavailable prerequisites remain visible. Advanced settings use `--set` and `--secret-file`, and `setup effective --json` reports redacted configuration provenance. The separate `cortex` plugin contains investigation and observability skills. No automatic lifecycle hooks are shipped.

## Codex and portable clients

The portable plugin manifest discovers these same skills. Configure an existing Cortex MCP connection explicitly using the client’s secret storage. Claude keeps its existing connection configuration. Neither plugin registers lifecycle hooks or auto-starts a collector.
