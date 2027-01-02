# Cortex documentation

New to Cortex? Start with the [README](../README.md). It says what Cortex does and how to install it.

## Use Cortex

| Document | What is in it |
| --- | --- |
| [SETUP.md](SETUP.md) | Install, connect and check it, step by step |
| [CONFIG.md](CONFIG.md) | Every setting |
| [CLI.md](CLI.md) | Every command |
| [OAUTH.md](OAUTH.md) | Sign in with Google |
| [SECURITY.md](SECURITY.md) | Who can do what, and how to keep it safe |
| [GUARDRAILS.md](GUARDRAILS.md), [REDACTION.md](REDACTION.md) | The limits Cortex keeps, and how it removes secrets |
| [runbooks/deploy.md](runbooks/deploy.md) | Backups, updates and going back |
| [Host metrics](../deploy/otel/hostmetrics/README.md) | Send the metrics of a machine with the OpenTelemetry Collector |

## Build on Cortex

| Document | What is in it |
| --- | --- |
| [CONTRIBUTING.md](../CONTRIBUTING.md) | How to send a change |
| [api.md](api.md) | The REST API |
| [mcp/](mcp/AGENTS.md) | The MCP tool: actions, sign-in, prompts, tests |
| [architecture.md](architecture.md) | How the code fits together |
| [ADDING_SOURCES.md](ADDING_SOURCES.md) | Teach Cortex a new kind of log |
| [INVENTORY.md](INVENTORY.md) | A list of all parts |
| [RUST.md](RUST.md) | The Rust version, the workspace, building and testing |
| [LIVE_QUALIFICATION.md](LIVE_QUALIFICATION.md) | Tests against a real running Cortex |
| [RELEASE.md](RELEASE.md), [RELEASING.md](../RELEASING.md), [CHECKLIST.md](CHECKLIST.md) | How a version is released |
| [repo/DOCUMENTATION.md](repo/DOCUMENTATION.md) | How these documents are kept right |
| [AGENTS.md](../AGENTS.md) | Instructions for AI agents that work on this code. `CLAUDE.md` and `GEMINI.md` are links to it |

## Folders

| Folder | What is in it |
| --- | --- |
| [mcp/](mcp/AGENTS.md) | Everything about the MCP tool |
| [plugin/](plugin/AGENTS.md) | The plugins and their skills |
| [repo/](repo/AGENTS.md) | The repository: layout, Git, scripts |
| [stack/](stack/AGENTS.md) | What Cortex is built with |
| [upstream/](upstream/AGENTS.md) | Where data comes from, and the services Cortex talks to |
| `contracts/` | Exact rules for behavior, storage and the API, and how much of each is built |
| `specs/`, `design/` | Plans and the thinking behind them. Check the status at the top before you believe that something exists |
| `runbooks/` | Step-by-step work on a running Cortex, unless a file says it is old |

## Agent Observatory

The Agent Observatory shows what AI agents did in your repositories. Its code is in `src/agent_observatory*`, `src/app/agent_observatory*`, `src/db/agent_observatory*`, `src/git_observer*`, `src/web_app.rs` and `web/`. Start with [architecture.md](architecture.md) and the [agent protocol](contracts/agent-protocol.md).

How it was planned: [research](research/2026-07-31-agent-observatory.md), [architecture](design/agent-observatory-architecture.md), [screens](design/agent-observatory-ui.md), [specification](specs/agent-observatory.md), [contract](contracts/agent-observatory.md) and [plan](plans/2026-07-31-agent-observatory-implementation.md). Parts of it are built and parts aren't, so look at the code to be sure.

## Older documents

Files with a date in `plans/`, `research/`, `reports/`, `reviews/`, `sessions/` and `superpowers/` describe one moment in the past. `rollout.md` is about moving to version 0.26, not a guide for installing today. For commands, settings and defaults, trust the guides above. The [CHANGELOG](../CHANGELOG.md) says what changed in each version.
