---
title: "Connect to MCP -- cortex"
created: "2026-07-30"
updated: "2026-07-30"
---

# Connect an AI app

`cortex setup` connects Claude Code, Codex and Gemini CLI for you. This page shows how to do it by hand.

Replace `http://localhost:3100` with the address of your server, and `your-cortex-token` with its `CORTEX_TOKEN`. On a server that setup made, the token is in `~/.cortex/.env`. Leave the `Authorization` part out if the server has no token.

## Claude Code

```bash
claude mcp add --transport http \
  --header "Authorization: Bearer $CORTEX_TOKEN" \
  cortex http://localhost:3100/mcp
```

`--scope` says where the connection is saved:

| Scope | Works in | File |
| --- | --- | --- |
| `local` (the default) | This project, only for you | `~/.claude.json` |
| `project` | This project, for everyone who uses it | `.mcp.json` in the project |
| `user` | All your projects | `~/.claude.json` |

Don't save a token in the `project` scope: that file is usually shared.

The `install-cortex` plugin in [`plugins/`](../../plugins/install-cortex) makes the same connection and asks for the address and the token.

## Codex

Add this to `~/.codex/config.toml`:

```toml
[mcp_servers.cortex]
url = "http://localhost:3100/mcp"

[mcp_servers.cortex.http_headers]
Authorization = "Bearer your-cortex-token"
```

## Gemini CLI

Add this to `~/.gemini/settings.json`:

```json
{
  "mcpServers": {
    "cortex": {
      "httpUrl": "http://localhost:3100/mcp",
      "headers": {
        "Authorization": "Bearer your-cortex-token"
      }
    }
  }
}
```

## Other apps

Most apps take an address and headers, much like Gemini CLI above. The key for the address is often `url`. Look in the app's own help for the file and the names.

## Without a server

If the database is on the same machine as the app, the app can start Cortex itself:

```json
{
  "mcpServers": {
    "cortex": {
      "command": "/path/to/cortex",
      "args": ["mcp"],
      "env": {
        "CORTEX_DB_PATH": "/data/cortex.db",
        "RUST_LOG": "warn"
      }
    }
  }
}
```

This has the same `cortex` tool as the server and needs no token. It only answers questions. It collects no logs and does no clean-up, so a Cortex server must still run somewhere to fill that database.

## Package for apps that install bundles

An MCP Bundle is one file that an app can install. Build it from a checkout of this repository:

```bash
just build-mcpb
# or explicitly:
bash scripts/build-mcpb.sh --target linux
bash scripts/build-mcpb.sh --target windows
```

Supported build combinations are Linux to Linux, Linux to Windows GNU
(`x86_64-pc-windows-gnu` plus MinGW), and native Windows to Windows. Native
Windows uses the installed Rust host toolchain; Windows-to-Linux and macOS
packaging are rejected so a host executable cannot be mislabeled. `--no-build`
still verifies the executable format, x86-64 architecture, and compiled Cortex
version before packaging.

The packaging CLI is installed from the exact version and integrity hashes in
`tools/mcpb/package-lock.json`; the script never runs a mutable `latest`
package.

The generated `dist/cortex-<version>-<target>.mcpb` bundles the release
`cortex` binary for that target and launches it as:

```bash
server/cortex mcp
# Windows bundles launch:
server/cortex.exe mcp
```

The bundle only answers questions. It reads `cortex.db` from the configured data
directory and does not start the syslog listener, HTTP MCP server, REST API,
Docker Compose, or deployment flows.

## Apps that can only start a program

Some apps can't connect to an address. If Cortex runs on another machine or in Docker, `mcp-remote` passes the calls on:

```json
{
  "mcpServers": {
    "cortex": {
      "command": "npx",
      "args": [
        "-y", "mcp-remote", "http://localhost:3100/mcp",
        "--transport", "http-only",
        "--header", "Authorization: Bearer your-cortex-token"
      ]
    }
  }
}
```

`mcp-remote` refuses plain `http` to another machine unless you add `--allow-http`. Do that only on a network you trust.

## Behind a reverse proxy

Use the public address instead, for example `https://cortex.example.com/mcp`. Cortex also has to know that name: see [the allowed names](TRANSPORT.md#reverse-proxy-hostorigin-validation).

## Check the connection

The first command needs no token. Leave the `Authorization` line out of the others if the server has none.

```bash
# Is Cortex running? It should answer {"status":"ok"}
curl -s http://localhost:3100/health

# Which tools does it have?
curl -s -X POST http://localhost:3100/mcp \
  -H "Authorization: Bearer $CORTEX_TOKEN" \
  -H "Content-Type: application/json" \
  -H "Accept: application/json, text/event-stream" \
  -d '{"jsonrpc":"2.0","id":1,"method":"tools/list","params":{}}'

# Ask it something
curl -s -X POST http://localhost:3100/mcp \
  -H "Authorization: Bearer $CORTEX_TOKEN" \
  -H "Content-Type: application/json" \
  -H "Accept: application/json, text/event-stream" \
  -d '{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"cortex","arguments":{"action":"stats"}}}'
```

If it doesn't work, check that:

1. Cortex is running: `cortex compose status`.
2. No firewall blocks port 3100, and Docker passes it on: `docker port cortex`.
3. The token in the app is the same as `CORTEX_TOKEN` on the server.

## See also

- [Sign-in and tokens](AUTH.md)
- [Settings](ENV.md)
- [How the connection works](TRANSPORT.md)
