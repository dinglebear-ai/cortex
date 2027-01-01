# Cortex plugin

Investigation and observability guidance for an existing Cortex service. This plugin ships `using-cortex` and `cortex-snippets`; the eleven specialized workflows are bundled as Labby Code Mode snippet sources. This plugin does not register an MCP connection. Install the separate `install-cortex` plugin for the guided installation skill and Cortex HTTP MCP connection.

## Codex and portable clients

The portable plugin manifest discovers these same skills. Configure an existing Cortex MCP connection explicitly using the client’s secret storage. Claude keeps its existing connection configuration. Neither plugin registers lifecycle hooks or auto-starts a collector.
