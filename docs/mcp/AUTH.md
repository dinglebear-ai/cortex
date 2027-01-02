---
title: "Authentication Reference -- cortex"
created: "2026-07-30"
updated: "2026-07-30"
---

# Authentication reference

## Overview

This page is about signing in to `/mcp`. Cortex checks either one fixed token (`CORTEX_TOKEN`), or a sign-in with Google (OAuth), or both. For OAuth, see [OAuth](../OAUTH.md). REST has its own tokens, `CORTEX_API_TOKEN` and `CORTEX_API_ADMIN_TOKEN`: see [Settings](../CONFIG.md).

## Bearer token

Once `CORTEX_TOKEN` is set, every request to `/mcp` needs this header:

```
Authorization: Bearer {CORTEX_TOKEN}
```

Make a token:

```bash
openssl rand -hex 32
```

Set it in `.env`:

```bash
CORTEX_TOKEN=<the-token>
```

`CORTEX_API_TOKEN` does not work here.

## Where the check happens

`src/mcp.rs` builds an `AuthLayer` from the shared `lab-auth` library and puts it in front of `/mcp`. A request with no token or a wrong one gets HTTP 401 and never reaches the tool.

## Addresses without a token

`GET /health` needs no token, so that Docker, Compose and a reverse proxy can check that Cortex runs. It reads from the database and answers `{"status": "ok"}`. `GET /health/full` does need `CORTEX_TOKEN` whenever `/mcp` needs a sign-in.

## Running without a sign-in

Cortex starts without a token or OAuth only in these cases:

- It listens only on its own machine, which is the default (`127.0.0.1`).
- `CORTEX_NO_AUTH=true` is set. If other machines can reach Cortex, it also needs `CORTEX_TRUSTED_GATEWAY_NO_AUTH=true`, which says that something in front of it, such as SWAG with Authelia, does the sign-in.

In any other case Cortex refuses to start. Without a sign-in, everyone who can reach the port can use every action.

## Plugin userConfig integration

When installed as a Claude Code plugin, the token is managed through `userConfig` in `plugins/install-cortex/.claude-plugin/plugin.json`:

```json
{
  "userConfig": {
    "api_token": {
      "type": "string",
      "title": "API Token",
      "description": "Bearer token for authenticating MCP requests. Required unless no_auth is true.",
      "sensitive": true
    },
    "no_auth": {
      "type": "boolean",
      "title": "Disable MCP auth",
      "default": false
    }
  }
}
```

Fields marked `"sensitive": true` are stored encrypted by Claude Code.
When `"no_auth": true`, token enforcement is disabled and `api_token` is not
required on loopback binds. Non-loopback binds also require
`CORTEX_TRUSTED_GATEWAY_NO_AUTH=true`.

## Security practices

- Tokens are compared in constant time (`lab_auth::middleware::tokens_equal`), so the time an answer takes gives nothing away
- Auth failure logs include HTTP method and path but never the submitted token value
- No tokens are logged at any log level, including `RUST_LOG=trace`
- Rotate credentials by updating `.env` and running `just restart`

## See also

- [ENV.md](ENV.md) -- environment variable reference
- [TRANSPORT.md](TRANSPORT.md) -- transport-specific auth behavior
- [../GUARDRAILS.md](../GUARDRAILS.md) -- full security guardrails
