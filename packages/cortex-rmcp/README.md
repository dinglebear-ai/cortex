![Cortex](https://raw.githubusercontent.com/dinglebear-ai/cortex/main/assets/brand/banner.png)

# Cortex

[![CI](https://github.com/dinglebear-ai/cortex/actions/workflows/ci.yml/badge.svg)](https://github.com/dinglebear-ai/cortex/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/dinglebear-ai/cortex)](https://github.com/dinglebear-ai/cortex/releases)
[![npm](https://img.shields.io/npm/v/@dinglebear/cortex)](https://www.npmjs.com/package/@dinglebear/cortex)
[![License: AGPL-3.0-only](https://img.shields.io/badge/license-AGPL--3.0--only-blue.svg)](LICENSE)

Find out what went wrong on your machines: one place for all their logs, for you and your AI app.

Cortex collects the logs of all your machines, and you can search them or ask your AI app what happened. It runs on your own hardware and keeps everything in one SQLite database file. Next to ordinary logs it also keeps Docker logs, the health of each machine, your shell history and your AI chats from Claude, Codex, Gemini CLI and Antigravity. So when a service breaks at 3 in the morning, you can see what changed just before.

## What you can do with it

- **Search everything.** Find a word in every log of every machine, and narrow it by machine, app, time or how serious it is.
- **See what happened around a moment.** Line up what all your machines logged before and after a problem.
- **Ask from your AI app.** Cortex is an MCP server, a program that gives an AI app such as Claude new tools. Ask "why did Plex restart last night?" and the app looks it up.
- **Spot what is unusual.** Compare today with yesterday, see errors that keep coming back, and notice machines that went quiet.
- **See how things fit together.** Cortex maps which containers, services, domains and machines belong together, and shows the logs behind each link.
- **Look back at your AI sessions.** Search past chats and see which tools, skills and hooks they used.
- **Get a message.** If you turn it on, Cortex tells you about full disks, crashed containers, bans and silent machines.

> [!IMPORTANT]
> Cortex is made for a home lab or a small group of machines that you trust. Don't put it on the public internet without a sign-in in front of it. It is not meant for a large company's log archive or security monitoring.

## Contents

- [Quick start](#quick-start)
- [Try it out](#try-it-out)
- [Send your logs to Cortex](#send-your-logs-to-cortex)
- [How Cortex works](#how-cortex-works)
- [Ways to use it](#ways-to-use-it)
- [Messages when something goes wrong](#messages-when-something-goes-wrong)
- [Settings](#settings)
- [Keeping it safe](#keeping-it-safe)
- [Storage and backups](#storage-and-backups)
- [Run it with Docker Compose](#run-it-with-docker-compose)
- [Everyday commands](#everyday-commands)
- [What Cortex does not do](#what-cortex-does-not-do)
- [Work on Cortex](#work-on-cortex)
- [More documentation](#more-documentation)
- [License](#license)

## Quick start

### Install it

On Linux (x64 or ARM64) and on a Mac with an Apple chip:

```sh
curl -fsSL https://raw.githubusercontent.com/dinglebear-ai/cortex/main/install.sh | sh
```

On Windows x64:

```powershell
irm https://raw.githubusercontent.com/dinglebear-ai/cortex/main/install.ps1 | iex
```

The installer checks the download against its checksum and then starts `cortex setup start`. That asks what this machine should be:

- **Server**: the one machine that stores the logs. It needs Docker and Docker Compose. Setup creates the settings, the database and 2 separate tokens (long random passwords), one for AI apps and one for the command line.
- **Client**: a machine where you only ask questions. Setup connects the AI apps you choose.
- **Agent**: a machine that sends its logs to the server. Setup looks at what it could collect and turns on only what you pick.

On a server, it also asks how people sign in, who can reach it, and whether to make a backup every 6 hours.

To answer the questions up front, for example in a script:

```sh
cortex setup start --role server --clients codex,claude,gemini
cortex setup start --role client --server https://cortex.example.com \
  --token-file /private/mcp-token --api-token-file /private/rest-token
cortex setup start --role agent --server https://cortex.example.com \
  --token-file /private/ingest-token --capabilities docker,transcripts
```

The first time, a script has to pass `--role`. After that, setup remembers it. Add `--dry-run --json` to see what would happen without installing anything. `--backup-schedule` or `--no-backup-schedule` answers the backup question, `--set KEY=VALUE` changes any other setting, and `--secret-file KEY=PATH` does the same for a secret.

### Check that it works

```sh
cortex setup verify --json
```

This signs in to the server the way your AI app and the command line do. It does not prove that logs arrive, so look for a fresh line with `cortex tail` too.

`cortex setup effective --json` shows the settings in use, with secrets hidden. `cortex update` installs a new version and keeps your settings. It respects a version you have pinned.

The [setup guide](docs/SETUP.md) has every choice in detail. The [deployment runbook](docs/runbooks/deploy.md) covers backups and going back to an older version.

### Let your AI app do the setup

```sh
npx skills add dinglebear-ai/cortex --skill install-cortex
```

Then start a new chat and type `$install-cortex`.

### Connect your AI app

Setup does this for Codex, Claude and Gemini CLI. To do it by hand, add this to your app's MCP settings, with the address of your server and the value of `CORTEX_TOKEN`:

```json
{
  "mcpServers": {
    "cortex": {
      "url": "http://127.0.0.1:3100/mcp",
      "headers": {
        "Authorization": "Bearer your-cortex-token"
      }
    }
  }
}
```

If the database is on the same machine, your app can also read it directly, without a server. You need Node.js 18 or newer:

```json
{
  "mcpServers": {
    "cortex": {
      "command": "npx",
      "args": ["-y", "@dinglebear/cortex", "mcp"],
      "env": {
        "CORTEX_DB_PATH": "/absolute/path/to/cortex.db"
      }
    }
  }
}
```

This second way only answers questions. It doesn't collect logs.

The npm package also gives you the command line:

```sh
npx -y @dinglebear/cortex --help
npm install --global @dinglebear/cortex
```

## Try it out

Ask your AI app:

- "Is Cortex running, and which machines send it logs?"
- "Show me the errors from the last hour."
- "What happened on my server around 3 this morning?"

Or use the command line:

```bash
cortex status
cortex tail -n 20
cortex search "oom killer" --host devhost --since 1h
cortex filter --severity err --since 6h
cortex timeline --since 24h
```

Start with a small question and follow what you find. For an AI app, the first call to make is `{"action":"status"}`. After that, `tail`, `errors`, `search`, `timeline` and `context` narrow it down.

## Send your logs to Cortex

Cortex can take in logs in several ways. Use one or mix them.

| What | How it arrives |
| --- | --- |
| System logs | Over syslog, the standard way for machines and network gear to send logs |
| Docker logs and events | From the Cortex agent on each machine |
| Log files | Cortex follows the files you name |
| Machine health | The agent reports load, memory, disks, network, processes and containers |
| AI chats | From Claude Code, Codex, Gemini CLI and Antigravity |
| Shell history and agent commands | The agent sends them, if you allow it |
| OpenTelemetry data | Logs, metrics and traces over HTTP |
| A list of what you run | Cortex collects it from your machines and services |

### System logs

Cortex listens for syslog on port 1514, over UDP and TCP. Point your router, switch or server at it. To send a test line from a Linux machine:

```bash
logger -n your-cortex-server -P 1514 --tcp "test from $(hostname)"
```

Ready-made settings for rsyslog, syslog-ng, WSL and network gear are in [Forwarder templates](docs/contracts/forwarder-dropins.md).

Syslog has no passwords: anyone who can reach the port can send lines. Keep the port inside your network, and set `CORTEX_ALLOWED_SOURCE_CIDRS` to the addresses that may send.

Cortex understands the common syslog formats (RFC 3164 and RFC 5424) and keeps the original line next to what it read from it. It knows more about lines from AdGuard, Authelia, Docker, fail2ban, the Linux kernel, SWAG and reverse proxies. These are the limits it starts with:

- A message can be up to 8 KiB.
- Up to 512 TCP connections can be open at once. One that is idle for 300 seconds is closed.
- Lines are saved in groups of up to 100, at least every 500 ms.
- Up to 10,000 lines can wait to be saved.

### Docker

The best way is the host-local agent: run the Cortex agent on each Docker machine. It reads the local Docker socket and sends the logs on. You don't have to change Docker's own log settings.

There is also an older compatibility mode, where the server fetches logs from other machines' Docker over HTTP. It is off. `CORTEX_DOCKER_HOSTS` turns each name into `http://host:2375`, which has no encryption and no password, so use it only on a closed private network. A hosts file lets you give safer addresses.

### Log files

```bash
cortex ingest filetail add /var/log/app.log --tag app
cortex ingest filetail list
```

Cortex only follows files inside the folders you allowed, and refuses links that lead out of them. In a container it sees one read-only folder for this, not your whole disk.

### Machine health

The agent sends a small report at set times to `POST /v1/heartbeats`, up to 256 KiB each. Cortex uses it to tell you how a machine is doing and when one goes quiet. These reports are kept for a shorter time than logs.

The agent sends new log lines, Docker events, chats and shell history as they appear. It also checks now and then for anything it missed.

### AI chats

Cortex reads chats from these folders:

- Claude Code: `~/.claude/projects`
- Codex: `~/.codex/sessions` and `~/.codex/worktrees`
- Gemini CLI: `~/.gemini/tmp`
- Antigravity on the desktop: `~/.gemini/antigravity/brain/<session>/.system_generated/logs/transcript.jsonl`
- Antigravity on the command line: `~/.gemini/antigravity-cli/brain/<session>/.system_generated/logs/transcript.jsonl`

For Antigravity it reads only those files, in which Antigravity has already removed private parts. It doesn't open its chat databases.

Besides the text, Cortex notes which skills, MCP tools and hooks were used, when the app writes that down. If an app doesn't, Cortex says so and doesn't count it as zero.

An agent can send chats from another machine, so the AI app and the database don't have to be on the same one.

### OpenTelemetry

Cortex accepts OpenTelemetry data as protobuf over HTTP. It doesn't support gRPC.

| Address | For | Largest request |
| --- | --- | ---: |
| `POST /v1/logs` | Logs | 4 MiB |
| `POST /v1/metrics` | Metrics, up to 5,000 points at a time | 8 MiB |
| `POST /v1/traces` | Traces | 8 MiB |

All 3 need `CORTEX_TOKEN`, the same token your AI app uses. On a server that setup made, it is in `~/.cortex/.env`. `CORTEX_API_TOKEN` and `CORTEX_API_ADMIN_TOKEN` don't work here. Once the server has this token, it always checks it, also on its own machine. You can leave it out only if the server listens on its own machine and has neither a token nor OAuth, or if `CORTEX_NO_AUTH=true` turns the check off.

Programs that send this data can't sign in through a browser. So if you use OAuth only and the server can be reached from other machines, Cortex won't start until you also set `CORTEX_TOKEN`.

### A list of what you run

```bash
cortex ingest inventory refresh --json
cortex ingest inventory status --json
```

Cortex can look at your machines over SSH and collect what runs there: Compose files, reverse proxy and AdGuard Home settings, processes, disks, projects, Docker, Tailscale, UniFi, Unraid and media services. It checks the identity of each machine before it connects, and removes secrets before it saves anything.

The result is in `~/.cortex/inventory`:

- `normalized/homelab.json`: the cleaned-up list
- `collection-state.json`: what worked, when, and any warnings
- `raw/<run-id>/...`: the supporting files, with secrets removed

The `map` action reads that list. It doesn't start a new collection.

## How Cortex works

Cortex is one program. The command line, the web page, the REST API and the MCP tool all use the same code underneath, so they give the same answers and follow the same limits.

```text
                       WHAT COMES IN

  Syslog UDP/TCP       OpenTelemetry      Docker
  Log files            Machine health     AI chats
  Shell history        Agent commands     What you run
          \               |                    /
           \              |                   /
            +---- read, tidy up, remove secrets ----+
                              |
                   one SQLite database file
                              |
             +----------------+----------------+
             |                                 |
      what really arrived            summaries made from it
      logs, health, chats,           totals, repeating errors,
      list of what you run           map of how things connect
             |                                 |
             +----------------+----------------+
                              |
       command line     REST API     MCP tool     web page
```

The summaries can always be built again. What really arrived is never changed to fit them.

In the background, Cortex removes old logs, keeps the database tidy, follows your files and Docker, looks for repeating errors, sends messages and refreshes the map. Large questions wait for each other, so they can't hold up new logs.

When you stop it, Cortex finishes open requests, gives background work 10 seconds and the last logs 5 seconds, and then tidies the database. A database step that is already running can't be stopped halfway.

### The map of your machines and services

The map connects machines, services, containers, domains, AI projects and repeating errors. Each link says how sure Cortex is, why it thinks so, and which logs show it.

```bash
cortex graph around host nashost
cortex graph explain --help
```

Treat it as a helpful summary. If the map and the logs disagree, believe the logs.

### Errors that keep coming back

Cortex can group errors that repeat, so you see each once with a count. You can mark one as seen, with a note, or take that back. This is off until you set `CORTEX_ERROR_DETECTION_ENABLED=true`.

```bash
cortex alerts signatures
```

### Questions about your AI sessions

Cortex can list and search sessions by project, show your activity in blocks of 5 hours, find moments where you got frustrated, and line up a session with what your machines did at the time. All of that is plain counting and searching, with no AI involved.

You can also have an AI judge how well a skill, an MCP tool or a hook works. That runs only from the command line on your own machine, with `cortex assess` (for MCP tools, `cortex sessions mcpassess`). It isn't available over MCP or REST, because it starts another program.

`CORTEX_LLM` picks which one: `codex` (the default) or `gemini`. Add a model to pin it, such as `CORTEX_LLM=codex/gpt-5.5` or `CORTEX_LLM=gemini/gemini-3.1-flash-lite-preview`. That wins over `--model`. If the value is empty or unknown, the command fails and doesn't try another. With `--no-llm` you need neither. The older `CORTEX_CODEX_MODEL` and `CORTEX_HEADLESS_GEMINI_MODEL` are ignored.

These limits keep it in check:

- One at a time, at most 3 a minute and 30 an hour for each kind.
- It stops after 120 seconds.
- At most 1 MiB goes in and 256 KiB comes out.
- If one kind keeps failing, Cortex pauses it for a while.
- Every run is written down, also when it fails or is refused.
- `CORTEX_LLM_ENABLED` turns all of it off. Nothing runs in the background unless you allow it.

## Ways to use it

### Command line

`cortex --help` lists every command, and `cortex <command> --help` explains one.

| Command | What it is for |
| --- | --- |
| `search`, `filter`, `tail` | Find log lines |
| `hosts`, `apps`, `entity`, `graph` | See what you have and how it connects |
| `analysis`, `correlate`, `state`, `stats`, `timeline` | Look into a problem |
| `artifactevents` | See which skills and other add-ons were used |
| `sessions`, `assess` | Look at AI sessions |
| `alerts` | See repeating errors and past messages |
| `ingest`, `heartbeat` | Collect logs, files and machine health |
| `serve`, `mcp` | Run the server, or only answer questions |
| `doctor`, `status`, `db`, `compose` | Check and maintain Cortex |
| `setup`, `update`, `config`, `completions` | Install, update and configure it |

To ask a server on another machine, set `CORTEX_URL` and `CORTEX_API_TOKEN` and add `--http`, or set `CORTEX_USE_HTTP=true`. Without that, the commands read the database on the machine you are on.

### AI apps (MCP)

Cortex offers one MCP tool named `cortex`. Its `action` field says what to do. There are 62 actions: 55 that only read and need the `cortex:read` permission, 6 that need `cortex:admin` (`artifact_evidence_record`, `ack_error`, `unack_error`, `file_tails`, `notifications_test` and `llm_invocations`), and `help`, which only needs you to be signed in. The [coverage list](tests/TEST_COVERAGE.md) has the current number.

#### All actions

| For | Actions |
| --- | --- |
| Finding log lines | `search`, `filter`, `tail`, `errors`, `get`, `context` |
| Machines, apps and health | `hosts`, `apps`, `source_ips`, `status`, `stats`, `ingest_rate`, `silent_hosts`, `clock_skew` |
| Looking into a problem | `timeline`, `patterns`, `anomalies`, `compare`, `correlate`, `topic_correlate`, `similar_incidents`, `recurring_error_comparison`, `incident_context` |
| What you run | `map`, `host_state`, `fleet_state`, `correlate_state`, `graph`, `compose_status`, `compose_doctor` |
| AI sessions | `sessions`, `session_page`, `search_sessions`, `session_investigate`, `evidence_scope`, `abuse`, `abuse_incidents`, `abuse_investigate`, `ai_correlate`, `usage_blocks`, `project_context`, `list_ai_tools`, `list_ai_projects` |
| Skills, MCP tools and hooks | `skill_events`, `skill_incidents`, `skill_investigate`, `mcp_events`, `mcp_incidents`, `mcp_investigate`, `hook_events`, `hook_incidents`, `hook_investigate`, `artifact_evidence` |
| Errors and admin | `unaddressed_errors`, `ack_error`, `unack_error`, `notifications_recent`, `notifications_test`, `file_tails`, `llm_invocations`, `artifact_evidence_record` |
| Help | `help` |

[docs/mcp/SCHEMA.md](docs/mcp/SCHEMA.md) explains the fields of each.

#### Ready-made prompts

Cortex comes with 12 prompts that walk an AI app through a common problem:

- `infra.incident-triage`
- `infra.host-health`
- `infra.service-outage`
- `infra.security-auth-review`
- `infra.noise-reduction`
- `infra.agent-change-correlation`
- `infra.docker-container-regression`
- `infra.network-dns-failure`
- `infra.storage-pressure`
- `infra.auth-bruteforce`
- `infra.syslog-forwarding-gap`
- `infra.after-deploy-check`

[docs/mcp/PROMPTS.md](docs/mcp/PROMPTS.md) says what each needs and gives back.

#### MCP Apps query widget

Apps that can show small web pages in a chat get a search box for your logs. Other apps get the same answers as text. Cortex offers these resources:

| Address | What it is |
| --- | --- |
| `cortex://schema/mcp-tool` | The fields of the `cortex` tool |
| `cortex://schema/prompt-output` | The form of a structured incident answer |
| `ui://cortex/query-widget` | The search box |

### Web page

Open `/app` on your server, for example `http://127.0.0.1:3100/app`, and paste your `CORTEX_API_TOKEN`. You see the state of Cortex and your machines, recent logs and the map, and you can ask it to look into something. The page forgets the token when you close it, and loads nothing from other sites.

It is an early version for looking into problems, not a full monitoring dashboard.

### REST API

The REST API is for your own scripts. It lives under `/api/`, needs `CORTEX_API_TOKEN`, and covers nearly everything above plus database checks and backups. Some admin calls also need `CORTEX_API_ADMIN_TOKEN`. The calls behind the web page are under `/api/v1/`. See [docs/api.md](docs/api.md).

### Claude Code plugins

There are 2 plugins in this repository:

| Plugin | What it gives you |
| --- | --- |
| [`plugins/install-cortex`](plugins/install-cortex/README.md) | The `install-cortex` skill, and the connection to your Cortex server |
| [`plugins/cortex`](plugins/cortex/README.md) | The `using-cortex` and `cortex-snippets` skills, with 11 ready-made ways to look into a problem |

Neither runs anything on its own when Claude Code starts (they have no hooks). After you install, update or change the plugin settings, run `cortex setup pluginhook`. See [docs/plugin/HOOKS.md](docs/plugin/HOOKS.md) for the setup steps and [docs/plugin/PLUGINS.md](docs/plugin/PLUGINS.md) for the plugin files.

### Health checks

- `GET /health` says whether Cortex is running. It needs no sign-in, so containers and proxies can use it.
- `GET /health/full` also says how well logs come in. It needs `CORTEX_TOKEN`; signing in with OAuth is not enough. The cases where it is not checked are the same as for [OpenTelemetry](#opentelemetry).

## Messages when something goes wrong

Cortex can send you a message through [Apprise](https://github.com/caronc/apprise), which passes it on to the app you use. This is off until you set `CORTEX_NOTIFICATIONS_ENABLED=true`.

It can tell you about:

- A program that was killed because memory ran out
- A container that stopped with an error
- fail2ban bans
- Failed second-step sign-ins in Authelia
- A disk that fills up
- Logs that come in faster than Cortex can save them
- No logs at all
- A machine that stopped reporting its health
- A log source that used to send all the time and went quiet

You can turn each on or off and set its limits. Cortex doesn't repeat the same message again and again, tries again when sending fails, and can send a summary every day. Sources that are quiet by nature, such as chats and shell history, don't count as gone quiet.

## Settings

Cortex reads its settings in this order. Later ones win:

1. Its built-in defaults
2. `config.toml` in the folder where you start it
3. `.env` in `$CORTEX_HOME`, normally `~/.cortex/.env`
4. Environment variables

What you get if you change nothing:

| Setting | Default |
| --- | ---: |
| Syslog address | `0.0.0.0:1514`, UDP and TCP |
| Web, REST and MCP address | `127.0.0.1:3100` |
| Database file | `/data/cortex.db`, unless setup or you choose another |
| How long logs are kept | 90 days |
| Most data in the database | 1,024 MiB |
| Cleanup stops at | 900 MiB, adjusted if you raise the limit a lot |
| Cleanup runs every | 60 seconds |
| Open database connections | 8 |
| Database memory cache | 128 MiB |
| Database file mapped into memory | 256 MiB |
| Large questions at a time | 1 |
| Write-ahead log is tidied at | 256 MiB |
| Remove secrets from AI chats | On |
| Messages | Off |
| Looking for repeating errors | Off |
| Fetching Docker logs from the server | Off |
| AI work in the background | Off |

The ones you are most likely to need:

| Variable | What it sets |
| --- | --- |
| `CORTEX_HOME` | The folder for settings and working files |
| `CORTEX_DB_PATH` | The database file |
| `CORTEX_RECEIVER_HOST`, `CORTEX_RECEIVER_PORT` | Where Cortex listens for syslog |
| `CORTEX_ALLOWED_SOURCE_CIDRS` | Which addresses may send syslog |
| `CORTEX_HOST`, `CORTEX_PORT` | Where the web page, REST and MCP are |
| `CORTEX_TOKEN` | The token for AI apps, agents and OpenTelemetry |
| `CORTEX_API_TOKEN` | The token for REST, the web page and the remote command line |
| `CORTEX_API_ADMIN_TOKEN` | An extra token for admin calls over REST |
| `CORTEX_AUTH_MODE` | `bearer` (a token) or `oauth` (sign in with Google) |
| `CORTEX_PUBLIC_URL` | The public address, needed for OAuth |
| `CORTEX_ALLOWED_HOSTS`, `CORTEX_ALLOWED_ORIGINS` | Which names and web pages may talk to Cortex |
| `CORTEX_RETENTION_DAYS` | How long logs are kept |
| `CORTEX_MAX_DB_SIZE_MB` | The most data to keep in the database |
| `CORTEX_MIN_FREE_DISK_MB` | Stop saving when the disk has less free space than this |
| `CORTEX_FILE_TAIL_ALLOWED_ROOTS` | Folders with files that Cortex may follow |
| `CORTEX_DOCKER_INGEST_ENABLED` | Let the server fetch Docker logs from other machines |
| `CORTEX_SCRUB_PROMPTS` | Remove secrets from AI chats |
| `CORTEX_NOTIFICATIONS_ENABLED` | Send messages |
| `CORTEX_LLM` | Which AI judges sessions: `codex[/MODEL]` or `gemini[/MODEL]` |
| `CORTEX_LLM_ENABLED` | Allow that at all |
| `RUST_LOG` | How much Cortex writes about its own work |

[docs/CONFIG.md](docs/CONFIG.md) has all of them.

### The agent on a Mac

Log in on the Mac's own screen first, then run:

```bash
cortex setup heartbeatagent install
cortex setup heartbeatagent check
```

Before that, set `CORTEX_HEARTBEAT_TARGET` to your server's address and `CORTEX_HEARTBEAT_TOKEN` to the server's `CORTEX_TOKEN`. `CORTEX_API_TOKEN` won't work, because it only allows questions. The [Mac agent guide](docs/SETUP.md#10-macos-heartbeat-agent) covers what it can collect, where it keeps files, and how to repair or remove it.

## Keeping it safe

Cortex uses separate tokens, so one that leaks doesn't open everything.

**AI apps (MCP)**

- `CORTEX_TOKEN` lets an app sign in. It can only read, unless you set `CORTEX_STATIC_TOKEN_ADMIN=true`.
- With OAuth, each person signs in and gets read or admin permission.
- Cortex refuses to listen on your network without a sign-in. The only way around that is to say outright that a gateway you trust does it.

**REST**

- It is not available until you set `CORTEX_API_TOKEN`, which is a different token from `CORTEX_TOKEN`.
- Sensitive admin calls can need `CORTEX_API_ADMIN_TOKEN` as well.

**Incoming data**

- Syslog has no sign-in. Protect it with your firewall and `CORTEX_ALLOWED_SOURCE_CIDRS`.
- OpenTelemetry, machine health, chats, shell history and agent commands need `CORTEX_TOKEN` when it is set.
- Without a token, those addresses work only from the same machine, unless you set up another protection yourself.

**What is stored**

- Cortex tries to remove passwords and tokens from AI chats before it saves them. It can miss some.
- It removes secrets from the list of what you run.
- Answers over MCP and REST never include settings files that hold passwords.
- The agent needs the Docker socket and the inventory needs SSH keys. Both give a lot of access, so give Cortex its own SSH key, not your whole `~/.ssh` folder.

Before you let other machines reach Cortex, read [docs/SECURITY.md](docs/SECURITY.md), [docs/GUARDRAILS.md](docs/GUARDRAILS.md) and [docs/OAUTH.md](docs/OAUTH.md).

## Storage and backups

Everything is in one SQLite database. The data in it can grow to 1,024 MiB unless you allow more. Cortex deletes the oldest logs when they pass the age you set or when the database gets too big. If cleaning up isn't enough, it stops saving new logs until there is room again. Errors and worse are kept past the age limit, but can still be deleted when space runs out.

This limit counts the data in the database, not every file on the disk. SQLite also keeps a file with recent writes (`-wal`), which can grow for a while, so leave spare room. To stop saving when the disk itself runs low, set `CORTEX_MIN_FREE_DISK_MB`, which is off at first.

If you set `CORTEX_MIN_FREE_DISK_MB` and something else fills the disk, Cortex stops saving but doesn't delete your logs to make room.

```bash
cortex db status
cortex db integrity
cortex db checkpoint
cortex db backup
cortex db vacuum --help
```

Use `cortex db backup` to make a copy. Don't just copy the `.db` file while Cortex is running: the copy can be broken. Only one of these jobs runs at a time. If another is busy, you get a message to try again.

### What is the original and what can be rebuilt

These are the originals:

- Log lines, each with the text as it arrived
- Machines and where their logs come from
- AI chats, how far each was read, and lines that couldn't be read
- Machine health reports
- The list of what you run
- Repeating errors, and what you marked as seen
- Skill, MCP tool and hook use
- Messages sent
- AI judgements that were run

Cortex can rebuild these from them:

- Session and hourly summaries
- Inventory totals
- When each source was last heard
- The map and its links

### Database versions

The database has had 66 sequential schema migrations, which are changes to its layout. Cortex applies new ones when it starts after an update. Most are quick. With a lot of AI chats, migrations 60 and 61 rebuild the chat search and can make that one start take longer. The first refresh after migration 66 rebuilds all session summaries once. Make a backup before you update.

When an agent can't reach the server, it keeps up to 4,096 chat records or 4 MiB, and for one source at most 3,072 records or 3 MiB, for a day. If it has to drop some, it records the gap, so you can see that something is missing. The server remembers for 7 days which records it has already received.

## Run it with Docker Compose

`cortex setup start --role server` does this for you. To do it by hand, from a copy of this repository:

```bash
docker network inspect cortex >/dev/null 2>&1 || docker network create cortex
cp .env.example .env
bash scripts/prepare-compose-dirs.sh
docker compose up -d
curl -fsS http://127.0.0.1:3100/health
```

Set `CORTEX_API_TOKEN` in `.env` first, because the server needs it. Another network than `cortex` goes in `DOCKER_NETWORK`.

The third command makes the backup folder so that only you can read it. Compose is told not to make that folder itself, because it would belong to root. `CORTEX_BACKUP_DIR` picks another folder.

- `docker-compose.yml` builds the image from your copy.
- `docker-compose.prod.yml` uses the published image, `ghcr.io/dinglebear-ai/cortex:v<version>`.

Both listen for syslog on port 1514, keep port 3100 on the same machine, run without root rights, store the database in a volume, read your SSH key and folders without being able to change them, and use at most 2 GiB of memory unless you set another limit.

To check and repair a setup:

```bash
cortex setup check
cortex setup repair
```

### Where Cortex is published

| What | Name |
| --- | --- |
| Source code | `dinglebear-ai/cortex` |
| Program | `cortex` |
| npm package | `@dinglebear/cortex` |
| MCP Registry | `ai.dinglebear/cortex` |
| Container image | `ghcr.io/dinglebear-ai/cortex:v<version>` |

Downloads exist for Linux x64 and ARM64, macOS ARM64 and Windows x64. The npm package checks what it downloads against its checksum. Images from before the move to `dinglebear-ai` are still under the old name, but get no updates.

## Everyday commands

```bash
# Is everything all right?
cortex status
cortex doctor
cortex doctor binary

# Check and repair the setup
cortex setup check
cortex setup repair

# The container
cortex compose status
cortex compose doctor
cortex compose pull
cortex compose up
cortex compose restart
cortex compose logs

# What Cortex collects
cortex ingest inventory status --json
cortex ingest filetail list
cortex sessions doctor

# Updates and settings
cortex update --help
cortex config list
cortex completions zsh
```

On each machine, `cortex setup` can also install the parts that send chats, shell history and agent commands. See `cortex setup --help`, `cortex ingest --help` and `cortex heartbeat --help`.

## What Cortex does not do

- It runs on one machine with one database. It can't be spread over several.
- It takes OpenTelemetry over HTTP, not gRPC.
- It can't check who sends syslog. Your network has to.
- It doesn't let anyone run their own SQL or edit logs over MCP or REST.
- `cortex assess` only works with Codex or Gemini CLI installed on your machine.
- The list of what you run is only as good as the access you give, and as old as the last collection.
- It isn't built for several customers or for the open internet.

## Work on Cortex

Cortex is written in Rust (edition 2024). You also need `mise`, which installs the other tools, and `just`, which runs the common tasks:

```bash
mise install
just dev
just build
just check
just lint
just fmt
just test
just test-doc
just coverage
just coverage-html
just test-live
just validate-plugin
cargo xtask pre-push
```

`just test-live` (also `just live-smoke`) starts a real Cortex of its own and checks MCP, syslog, the command line, REST, the web page and log files. `just live-mcp` tries every MCP action. The other test sets are in [the live testing guide](docs/LIVE_QUALIFICATION.md).

Every pull request is checked for format, lint, tests, matching version numbers, the npm package, leaked secrets and known problems in dependencies. [tests/TEST_COVERAGE.md](tests/TEST_COVERAGE.md) and [docs/RELEASE.md](docs/RELEASE.md) say what is tested where.

## More documentation

| Document | What is in it |
| --- | --- |
| [docs/SETUP.md](docs/SETUP.md) | Installing and connecting, step by step |
| [docs/CONFIG.md](docs/CONFIG.md) | Every setting |
| [docs/CLI.md](docs/CLI.md) | Every command |
| [docs/api.md](docs/api.md) | The REST API |
| [docs/mcp/SCHEMA.md](docs/mcp/SCHEMA.md) | The MCP actions and their fields |
| [docs/mcp/PROMPTS.md](docs/mcp/PROMPTS.md) | The ready-made prompts |
| [docs/SECURITY.md](docs/SECURITY.md) | Who can do what |
| [docs/OAUTH.md](docs/OAUTH.md) | Signing in with Google |
| [docs/runbooks/deploy.md](docs/runbooks/deploy.md) | Backups, updates and going back |
| [docs/ADDING_SOURCES.md](docs/ADDING_SOURCES.md) | Teaching Cortex a new kind of log |
| [docs/architecture.md](docs/architecture.md) | How the code fits together |
| [docs/INVENTORY.md](docs/INVENTORY.md) | A list of all parts |
| [docs/RELEASE.md](docs/RELEASE.md) | How a version is released |
| [docs/repo/DOCUMENTATION.md](docs/repo/DOCUMENTATION.md) | How these documents are kept right |
| [docs/README.md](docs/README.md) | The list of all documents |
| [CONTRIBUTING.md](CONTRIBUTING.md) | How to send a change |
| [AGENTS.md](AGENTS.md) | Instructions for AI agents that work on this code |
| [CHANGELOG.md](CHANGELOG.md) | What changed in each version |

Dated plans and session notes show how things were decided. They don't describe how Cortex works today.

## License

Original Dinglebear-authored portions of this project are licensed under [AGPL-3.0-only](LICENSE). Separate commercial licensing is available for organizations that need terms outside the AGPL. Third-party material remains under its original license. See [LICENSING.md](https://github.com/dinglebear-ai/cortex/blob/main/LICENSING.md).
