---
title: "Set up Cortex"
created: 2026-04-04
updated: 2027-01-02
---

# Set up Cortex

This guide takes you from nothing to a running Cortex. Most people only need the first part.

<a id="managed-installation-recommended"></a>

## Install it (recommended)

You don't need Rust, a copy of this repository, `just` or tokens you made yourself. Run the installer once. It checks the download and then starts `cortex setup start`:

```sh
curl -fsSL https://raw.githubusercontent.com/dinglebear-ai/cortex/main/install.sh | sh
```

On Windows x64:

```powershell
irm https://raw.githubusercontent.com/dinglebear-ai/cortex/main/install.ps1 | iex
```

It works on Linux x64 and ARM64, macOS ARM64 and Windows x64. The installer adds the folder with the `cortex` command to your shell settings, or to your user PATH on Windows. Set `CORTEX_INSTALL_UPDATE_PATH=0` if you want to do that yourself, or `CORTEX_INSTALL_SKIP_SETUP=1` if you only want the program.

### Choose what this machine is

The first time, setup asks for a role: **server**, **client** or **agent**. It remembers the answer. In a script, pass `--role` the first time, and give tokens in files, not on the command line:

```sh
cortex setup start --role server --clients codex,claude,gemini
cortex setup start --role client --server https://cortex.example.com \
  --token-file /private/mcp-token --api-token-file /private/rest-token \
  --clients codex,claude
cortex setup start --role agent --server https://cortex.example.com \
  --token-file /private/ingest-token --capabilities docker,transcripts
```

- **Server** stores the logs. It needs Docker and Docker Compose. Setup creates the settings, a token for AI apps, another for REST, the database, the Compose files and the saved deployment settings, and then checks that it all answers.
- **Client** connects AI apps to your server. It installs no server and no database.
- **Agent** sends this machine's logs to your server. It installs no server and no database either. Setup uses the way your system runs background services, and tells you what is missing.

For an agent that should also connect AI apps, add `--secret-file CORTEX_TOKEN=/private/mcp-token` next to the token it sends logs with. For the command line over REST, use `--api-token-file`. Setup tells you which tokens are missing, and tries each one before it changes an AI app's settings.

An agent that runs in Docker has its own folder, `~/.cortex/heartbeat-agent-compose`. Changing or removing the agent doesn't touch the server's Compose files. Setup uses an older Compose folder again only when it holds nothing but the agent. On a Mac you have to be logged in on its screen, see [the Mac agent](#10-macos-heartbeat-agent).

### Choose what an agent collects

Setup shows for each kind of data whether you chose it, declined it, can't have it on this machine, or still have to set something. It never collects something just because it found it. You have to choose chats, shell history, agent commands and log files yourself.

The names for `--capabilities` are `docker`, `transcripts`, `journald`, `shell_history`, `agent_commands`, `file_tails` and `syslog_file`. Some work only on some systems or need a file path. If one you chose can't run, setup stops and tells you what to do.

### Change more settings

Give ordinary settings with `--set KEY=VALUE`, as often as you need, and secrets with `--secret-file KEY=PATH`. Setup keeps the secrets you already have, unless you give new ones.

```sh
cortex setup start --role server --set CORTEX_RETENTION_DAYS=90 \
  --set CORTEX_ALLOWED_SOURCE_CIDRS=192.168.1.0/24 --dry-run --json
cortex setup effective --json
cortex setup verify --json
```

- `--dry-run` shows what would happen and installs nothing.
- `setup effective` shows the settings in use and where each came from, with secrets hidden.
- `setup verify` signs in over MCP and asks for `status`. If you have a REST token, it tries that too.

An answer from `/health` only says that Cortex runs. It doesn't show that you can sign in or that logs arrive. So start your AI app again, ask it for Cortex's `status`, and check for each thing you collect that something new came in.

### What setup doesn't change

Setup leaves your reverse proxy, firewall, DNS, Google account and the machines that send syslog alone. Those are up to you.

On a new server, setup also asks:

- **How people sign in.** With OAuth you need a Google client ID, its secret and an admin email, see [Sign in with Google](OAUTH.md). Give the secret in a private file. If a fixed token should work next to OAuth, you choose that separately.
- **Who can reach the server.**
- **Whether to make a backup every 6 hours.** In a script, pass `--backup-schedule` or `--no-backup-schedule`. This needs the installed program and a working cron for your user.

To update later, run `cortex update`. It respects a version you have pinned. Backups, restoring, going back to an older version and doing it all by hand are in the [deployment runbook](runbooks/deploy.md).

<a id="advanced-source-development-and-manual-deployment"></a>

## Do it by hand, or from the source code

The steps below are for people who work on Cortex or want to do everything themselves. Use them instead of the installer, not after it.

## Prerequisites

| Program | Version | What for |
| --- | --- | --- |
| Rust | 1.99.1 | Set in `rust-toolchain.toml`, see [RUST.md](RUST.md) |
| cargo | comes with Rust | Builds the program |
| Docker | 24 or newer | Runs the container |
| Docker Compose | v2 or newer | Starts the container with its settings |
| just | newest | Runs the common tasks |
| openssl | any | Makes tokens |
| curl | any | Checks that Cortex answers |
| jq | any | Makes the answers easier to read (optional) |

## 1. Clone the repository

```bash
git clone https://github.com/dinglebear-ai/cortex.git
cd cortex
```

## 2. Install Rust

If you don't have Rust yet:

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
rustup show active-toolchain  # run this inside the cortex folder
```

## 3. Build

```bash
just build          # quick build for testing
just release        # fast program for daily use; also replaces your installed cortex command
```

To build without replacing the installed command:

```bash
cargo build --release --locked
```

## 4. Change the settings

```bash
cp .env.example .env
chmod 600 .env
```

Then edit `.env`. Set at least `CORTEX_API_TOKEN`, because the server needs it:

```bash
# Where Cortex listens for syslog
CORTEX_RECEIVER_HOST=0.0.0.0
CORTEX_RECEIVER_PORT=1514

# Web page, REST and MCP. 127.0.0.1 is this machine only. 0.0.0.0 needs CORTEX_TOKEN
CORTEX_HOST=127.0.0.1
CORTEX_PORT=3100

# The token for AI apps, agents and OpenTelemetry. Needed when other machines can reach Cortex
#   openssl rand -hex 32
CORTEX_TOKEN=

# The token for REST, the web page and the remote command line. Use another value
CORTEX_API_TOKEN=

# The database. /data is for the container; without Docker, choose a folder you can write to
CORTEX_DB_PATH=/data/cortex.db
CORTEX_POOL_SIZE=8
CORTEX_SQLITE_PAGE_CACHE_MB=128
CORTEX_SQLITE_MMAP_MB=256
CORTEX_HEAVY_READ_CONCURRENCY=1
CORTEX_WAL_CHECKPOINT_MB=256
CORTEX_RETENTION_DAYS=90

# How much Cortex writes about its own work
RUST_LOG=info
```

[CONFIG.md](CONFIG.md) has all settings.

### AI transcript roots

Cortex looks for AI chats only in these folders:

- Claude Code: `~/.claude/projects`
- Codex: `~/.codex/sessions` and `~/.codex/worktrees`
- Gemini CLI: `~/.gemini/tmp`
- Antigravity on the desktop: `~/.gemini/antigravity/brain`
- Antigravity on the command line: `~/.gemini/antigravity-cli/brain`

In the 2 Antigravity folders it reads only `<session>/.system_generated/logs/transcript.jsonl`, in which Antigravity has already removed private parts. It doesn't read the chat databases or other files there. Cortex reports skills, MCP tools and hooks only when the chat file really contains them.

On Linux, `cortex setup sessionswatch install` sets up a background service that may only read these folders. It decides once, when it starts, which folders to watch, and doesn't start if there are none. So setup makes the ones that are missing (`~/.claude/projects`, `~/.codex/sessions`, `~/.gemini/tmp` and both Antigravity `brain` folders), readable only by you (`0700`). If you install one of these apps later, Cortex already watches its folder. Setup never changes a folder that exists. It tells you when one is missing, isn't a folder, can't be read or written, or belongs to someone else.

## 5. Start it without Docker

```bash
just dev
```

Or directly:

```bash
cargo run
```

Cortex reads `config.toml` from the folder you start it in. It listens for syslog on `0.0.0.0:1514` (UDP and TCP), and for the web page, REST and MCP on `127.0.0.1:3100`.

## 6. Or start it with Docker

```bash
just up
```

Or without `just`:

```bash
bash scripts/prepare-compose-dirs.sh
docker compose up -d
```

`prepare-compose-dirs.sh` makes the backup folder so that only you can read it (`0700`). You need it, because Compose isn't allowed to make that folder itself.

In Docker, Cortex uses only its defaults and the environment variables. Your `config.toml` isn't copied into the image.

## 7. Check that it works

```bash
just health
```

Or:

```bash
curl http://localhost:3100/health
```

You should see:

```json
{"status":"ok"}
```

Send a test line and see whether it arrives. Leave out the `Authorization` line if you didn't set `CORTEX_TOKEN`:

```bash
logger -n localhost -P 1514 --tcp "test from $(hostname)"

curl -s -X POST http://localhost:3100/mcp \
  -H "Authorization: Bearer $CORTEX_TOKEN" \
  -H "Content-Type: application/json" \
  -H "Accept: application/json, text/event-stream" \
  -d '{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"cortex","arguments":{"action":"tail","n":5}}}' | jq .
```

If you like, check that the search box for AI apps is there too. You don't need such an app for this:

```bash
curl -s -X POST http://localhost:3100/mcp \
  -H "Authorization: Bearer $CORTEX_TOKEN" \
  -H "Content-Type: application/json" \
  -H "Accept: application/json, text/event-stream" \
  -d '{"jsonrpc":"2.0","id":2,"method":"resources/read","params":{"uri":"ui://cortex/query-widget"}}' | jq -r '.result.contents[0].mimeType'
# You should see: text/html;profile=mcp-app
```

The README says [what the search box does](../README.md#mcp-apps-query-widget).

## 8. Let your AI app help

```sh
npx skills add dinglebear-ai/cortex --skill install-cortex
```

Start a new chat and type `$install-cortex`. It runs the same setup commands as above. The plugin in `plugins/install-cortex` is for installing, the one in `plugins/cortex` is for looking into problems. Neither runs anything on its own when your AI app starts.

## 9. Send logs to Cortex

Point each machine at port 1514 of your server:

- **Linux**: a file such as `/etc/rsyslog.d/99-remote.conf` for rsyslog
- **WSL**: rsyslog, with the server's Tailscale address
- **UniFi**: Settings > System > Advanced > Remote Syslog
- **Routers and other devices**: their own syslog settings (on an AT&T BGW320: Diagnostics > Syslog)
- **Docker machines**: the host-local cortex agent, which reads each machine's own Docker socket. The older way below still works.

Ready-made settings for rsyslog, syslog-ng, WSL and network gear are in [Forwarder templates](contracts/forwarder-dropins.md).

### Optional Docker host log ingest

Use the host-local cortex agent if you can. It reads Docker logs from `unix:///var/run/docker.sock` on each machine and sends them on. Docker's own log settings stay as they are.

The `CORTEX_DOCKER_*` settings are an older compatibility mode (the legacy central pull). Here the server itself fetches the logs from other machines' Docker over HTTP.

If you use docker-socket-proxy for it, allow only what Cortex needs to read:

```env
CONTAINERS=1
EVENTS=1
PING=1
VERSION=1
POST=0
```

Then list the machines in `.env`, with commas between them:

```env
CORTEX_DOCKER_INGEST_ENABLED=true
CORTEX_DOCKER_HOSTS=edgehost,nashost,devhost
```

Each name becomes `http://<host>:2375`. Use this only on a private network you trust, such as Tailscale.

Cortex follows the containers that run, notices new ones, remembers how far it read, and tries again when a machine doesn't answer. Your containers start as usual even when Cortex is down.

An address that starts with `http://` has no encryption, so you have to allow it with `allow_insecure_http = true`. Do that only on a private network you trust, and let your firewall pass only Cortex, or put the address behind TLS with a sign-in. `CONTAINERS=1` lets anyone who reaches docker-socket-proxy read everything about your containers, not only their logs.

To test this way of collecting, start Cortex with `CORTEX_DOCKER_INGEST_ENABLED=true` and a throwaway Docker address, print a unique word from a short-lived container, and look for it with `search` or `tail`. Lines from a container have a `source_ip` such as `docker://<host>/<container>/<stream>`. Events such as `create`, `start`, `restart`, `die`, `stop`, `destroy`, `rename` and `oom` have `docker-event://<host>/<container>/<action>`. The usual quick test covers syslog, REST, the command line and log files, and the agent has its own tests.

## 10. macOS heartbeat agent

This section has all the rules for the Cortex agent on a Mac. Other pages link here.

### Install, check and remove it

Run these as the user whose data you want to collect. Don't use `sudo`:

```bash
cortex setup heartbeatagent install
cortex setup heartbeatagent check
cortex setup heartbeatagent remove
```

This sets up one LaunchAgent, a background program that macOS starts for your user:

| What | Value |
| --- | --- |
| its name in launchd | `ai.dinglebear.cortex-heartbeat-agent` |
| where launchd runs it | `gui/$UID` |
| its settings for macOS | `~/Library/LaunchAgents/ai.dinglebear.cortex-heartbeat-agent.plist` |
| its own settings, private | `~/.cortex/heartbeat-agent.env` |
| the program | `~/.local/lib/cortex/heartbeat-agent/cortex` |
| its ID and how far it read | stay in `~/.cortex/` |
| what it prints | `~/.cortex/logs/heartbeat-agent.log` and `heartbeat-agent.error.log`; the first starts over at 10 MiB |
| lock while something changes | `~/.cortex/heartbeat-agent.lifecycle.lock` |
| migration journal, the record of a change | `~/.cortex/heartbeat-agent-migration.json` |

`install` checks the settings, copies the program to the place above, writes the private files, starts the agent and checks that it runs. Run it again to repair or update it. macOS always starts the copy in that place, never a program you built, a Homebrew version, or a file in a temporary folder.

`check` changes nothing. It looks at who owns the files and who can read them, whether their content is right, whether the program is the one that was installed, whether macOS runs it, and whether data still arrives. Installation and delivery health are 2 separate answers: the agent can run and still fail to sign in or send.

```bash
cortex setup heartbeatagent check --json
```

`remove` stops only this agent for your user, and deletes its macOS settings and the program. It keeps the private settings, the ID, how far it read, the records and the logs in `~/.cortex/`. That way a new install doesn't send everything again, and you can still see what went wrong. Delete those files yourself only if you want to start over: after that, old records can be sent twice.

### You have to be logged in

The agent belongs to a login on the Mac's own screen. Over SSH you can manage it only while you are also logged in there. If you aren't, the commands stop and say so. The agent starts when you log in. It doesn't run before the first login, on the FileVault screen, or after you log out.

### Its settings and who can read them

The settings file holds only lines of the form `KEY=VALUE`. It isn't a shell script: no `export`, no variables inside values, no commands, no setting twice, no line breaks in a value. Setup warns about names it doesn't know and skips them. It refuses unknown names that look like a token, secret, password, proxy, certificate or program loader setting. It copies only the settings the agent needs. Values you set in your shell win over `~/.cortex/.env`. Once installed, the agent reads only `~/.cortex/heartbeat-agent.env`.

Settings, tokens, records and the macOS file have mode `0600` in folders with mode `0700`. The program has mode `0755`. Nobody else can change these files. `check` fails if they belong to someone else, are links, or are open to others. Tokens never go into the macOS file or onto the command line.

- `CORTEX_HEARTBEAT_TOKEN` lets the agent send data. Setup can take it from `CORTEX_TOKEN` in your managed settings. It has to be the same as the server's `CORTEX_TOKEN`.
- `CORTEX_TOKEN` on the server protects MCP, OpenTelemetry, machine health and everything agents send.
- `CORTEX_API_TOKEN` is only for asking questions over REST, for example to see whether your data arrived. It can't send data.

Use HTTPS if you can. Plain HTTP is fine only on a private network with its own protection, such as Tailscale, because anyone in between can read the token. That doesn't make shared Wi-Fi or a public address safe.

### What it can collect on a Mac

Everything except machine health is off until you turn it on:

| What | On a Mac | How to turn it on |
| --- | --- | --- |
| Machine health | yes, always | `CORTEX_HEARTBEAT_TARGET` and the token above |
| Claude, Codex and Gemini chats | yes | `CORTEX_AGENT_AI_TRANSCRIPT_FORWARD=true`; reads your own chat folders |
| Docker logs | with Docker Desktop or OrbStack | `CORTEX_AGENT_DOCKER=true`, and its socket in `CORTEX_AGENT_DOCKER_URL` |
| Shell history | yes | `CORTEX_AGENT_SHELL_HISTORY_FORWARD=true`; it may contain secrets |
| Commands that AI agents ran | yes | `CORTEX_AGENT_COMMAND_FORWARD=true`, and the file in `CORTEX_AGENT_COMMAND_SPOOL` |
| Log files | yes | `CORTEX_AGENT_FILE_TAILS` or `CORTEX_AGENT_SYSLOG_FILE`; macOS has to allow reading them |
| journald | no | macOS doesn't have it. If you set `CORTEX_AGENT_JOURNALD`, setup refuses |
| Updating itself | limited | `CORTEX_AGENT_AUTO_UPDATE`, see [below](#is-the-data-really-arriving) |

For each log file, the agent remembers how far it read and keeps one record that is still on its way, in a private folder next to its syslog files. The first time, it starts at the end of the file. After a restart it goes on where it was and sends the waiting record again, marked so that the server doesn't store it twice. Keep that folder when you replace the agent. If a file was cut short or its older part is gone, the agent reports a gap. If the server refuses a record for good, the agent stops reading that file, keeps the record and tells you: fix the settings or the server, then restart. A tag can't be empty or longer than 255 bytes.

For chats, history or files that macOS protects, you may have to allow Full Disk Access. Give it to the installed program from the table above, not to your terminal. Setup never opens up the Docker socket's permissions or offers Docker on the network without a password.

### Move from the older setup, and go back

The older setting `CORTEX_AGENT_AI_TRANSCRIPTS` becomes `CORTEX_AGENT_AI_TRANSCRIPT_FORWARD`. Setup rewrites only that line and keeps your comments and other settings. If both are there with the same value, the new one stays. If the values differ, setup stops and you decide.

There was also an older Python job, `ai.dinglebear.cortex-transcript-forwarder`, with the file `~/Library/LaunchAgents/ai.dinglebear.cortex-transcript-forwarder.plist`. Install stops that exact job before it starts the new agent, and writes down whether it was running. If the new agent doesn't start, it starts the old one again. It keeps the old file until data really arrives from the new agent. Remove the old job yourself only after the new agent passes both the installation check and the delivery check. It doesn't touch jobs with similar names. Never run both: you would get everything twice, and each would keep its own record of how far it read.

To go back, run `remove`, put the older settings back if needed, install the last Cortex version that worked, and run `install` and `check`. The ID and the record of how far it read stay, so no data is lost or sent again.

### If a change was interrupted

While something changes, Cortex holds the lock `~/.cortex/heartbeat-agent.lifecycle.lock`. A second command at the same time stops, so they can't mix up files. What is being changed is written to `~/.cortex/heartbeat-agent-migration.json`, and files are replaced in one step. The next command notices an interrupted change and either finishes it or stops and tells you what to do. Never delete a lock that is in use. Delete an old one only after you are sure that the process named in it is gone, and keep the other file until `check` says that all is well.

### Is the data really arriving?

A successful install doesn't prove it. For each thing you collect, make something unique appear in it, wait until the agent has sent it, and then look for it on the server with `CORTEX_API_TOKEN`. Check the text, the machine, the kind of source and the time. A shrinking backlog doesn't prove that the newest entry arrived.

Setup installs the program you have or one from a release. It doesn't publish releases. The agent updates itself only when there is a Mac download whose checksum or signature it can check, and otherwise it must refuse. HTTPS alone doesn't prove where a download came from. Don't count on automatic updates until you have seen one work.

## Troubleshooting

### "Connection refused" on the health check

- See whether the server runs: `docker compose ps` or `ps aux | grep cortex`.
- Check that `CORTEX_PORT` is the port you asked for.
- In Docker, port 3100 is only reachable from the same machine. To reach it from others, set `CORTEX_MCP_BIND=0.0.0.0` together with `CORTEX_TOKEN`.

### "401 Unauthorized" when a tool runs

- Check that `CORTEX_TOKEN` in `.env` is the same as the token in your AI app.
- Behind a reverse proxy such as SWAG, keep `CORTEX_TOKEN` set and let the proxy pass it on.

> **WARNING: don't "fix" a 401 by turning the sign-in off.** `CORTEX_NO_AUTH=true` with `CORTEX_TRUSTED_GATEWAY_NO_AUTH=true` turns off the sign-in **and** the check between reading and admin. Then anyone who reaches Cortex can also use the actions that change something, such as `ack_error`, `unack_error` and `notifications_test`. Use it only when a gateway in front of Cortex does the sign-in **and** port 3100 can't be reached from other machines (`CORTEX_MCP_BIND=127.0.0.1`, the default). Never combine it with a port that is open on your network. See [SECURITY.md](SECURITY.md).

### No syslog lines arrive

- Check that the port can be reached: `nc -zvu <host> 1514`.
- If you redirect port 514 to 1514, check your iptables rules.
- On the sending machine, check rsyslog: `systemctl status rsyslog`.
- Check the Docker port: `docker port cortex`.

### Database errors when it starts

- The data folder has to exist, and user ID 1000 has to be able to write to it.
- Check the volumes: `docker inspect cortex | jq '.[0].Mounts'`.
- `CORTEX_DB_PATH` has to be in a folder that Cortex can write to.

### Claude Code doesn't find the plugin

- Run `/plugin list` and look for `cortex` and `install-cortex`.
- Look for the plugin's folder in `~/.claude/plugins/cache/`.
- Refresh the marketplace you installed it from with `/plugin marketplace update`.

## OAuth Authentication

People can also sign in with Google instead of a fixed token. [Sign in with Google](OAUTH.md) explains:

- what to set up at Google (the redirect address, the client ID and its secret)
- which settings Cortex needs (`CORTEX_AUTH_MODE`, `CORTEX_PUBLIC_URL`, and the Google client ID and secret)
- the admin email, how long a sign-in lasts, and where the signing key is, in `config.toml`
- how to remove someone and how to replace the signing key
