---
title: "Cortex settings"
created: 2026-04-04
updated: 2027-01-02
---

# Cortex settings

Every setting of Cortex, its default and what it does. You only need to set what you want to change. Most people never touch more than the tokens and how long logs are kept.

## Configuration precedence

If you set the same thing in several places, the first of these wins:

1. Environment variables
2. `~/.cortex/.env` (or `$CORTEX_HOME/.env`), if it exists
3. `config.toml` in the folder where you start Cortex. It can hold just a few settings
4. The defaults in `src/config.rs`

`cortex setup` makes and repairs the `.env` file. The installed `cortex` command reads it too, so `cortex stats`, `cortex mcp` and `cortex serve mcp` use the same database and settings as the container.

## config.toml

This file is for running Cortex without Docker. It is **not** copied into the Docker image: a container uses only the defaults and environment variables.

```toml
[receiver]
host = "0.0.0.0"
port = 1514
max_message_size = 8192

[storage]
db_path = "/data/cortex.db"
pool_size = 8
sqlite_page_cache_mb = 128
sqlite_mmap_mb = 256
heavy_read_concurrency = 1
wal_checkpoint_mb = 256
retention_days = 90
wal_mode = true
max_db_size_mb = 1024
recovery_db_size_mb = 900
min_free_disk_mb = 0      # 0 = don't look at free disk space (default)
recovery_free_disk_mb = 0
cleanup_interval_secs = 60

[mcp]
host = "127.0.0.1"
port = 3100
server_name = "cortex"
allowed_hosts = ["cortex.example.com", "cortex.example.com:443"]
allowed_origins = ["https://cortex.example.com"]

[api]
# The token for REST. The server doesn't start without it.
# api_token = "your-api-token"

[docker_ingest]
enabled = false
reconnect_initial_ms = 1000
reconnect_max_ms = 30000

[[docker_ingest.hosts]]
name = "edge-host-a"
base_url = "http://edge-host-a:2375"
allow_insecure_http = true

[llm]
enabled = true
max_concurrent = 1
max_per_action_concurrent = 1
max_invocations_per_minute = 3
max_invocations_per_hour = 30
failure_threshold = 3
cooldown_secs = 300
timeout_secs = 120
max_prompt_bytes = 1048576
max_output_bytes = 262144
background_enrichment_enabled = false

[llm.actions.ai_assess]
enabled = true
```

`CORTEX_RECEIVER_HOST` and `CORTEX_HOST` take a name or an IP address without `:`, because the port has its own setting. `allowed_hosts` (`CORTEX_ALLOWED_HOSTS`) may include a port, such as `cortex.example.com:443`. `allowed_origins` (`CORTEX_ALLOWED_ORIGINS`) needs the whole address as a browser shows it, such as `https://cortex.example.com`.

## Environment variables

### Syslog

| Variable | Needed | Default | Secret | What it does |
| --- | --- | --- | --- | --- |
| `CORTEX_RECEIVER_HOST` | no | `0.0.0.0` | no | Address Cortex listens on for syslog, without the port |
| `CORTEX_RECEIVER_PORT` | no | `1514` | no | Port for syslog, UDP and TCP |
| `CORTEX_MAX_MESSAGE_SIZE` | no | `8192` | no | Largest message in bytes, for each UDP packet or line over TCP. Larger ones are dropped. |
| `CORTEX_MAX_TCP_CONNECTIONS` | no | `512` | no | How many TCP connections can be open at once |
| `CORTEX_TCP_IDLE_TIMEOUT_SECS` | no | `300` | no | Seconds of silence before a TCP connection is closed |
| `CORTEX_BATCH_SIZE` | no | `100` | no | How many lines are saved together |
| `CORTEX_FLUSH_INTERVAL` | no | `500` | no | Longest wait before lines are saved, in milliseconds |
| `CORTEX_WRITE_CHANNEL_CAPACITY` | no | `10000` | no | How many lines can wait to be saved |

Over TCP, a sender can keep the connection open and send many lines. The size limit counts for each line. A line that is too long is dropped and the next ones still arrive. If a line that is too long never ends, Cortex closes the connection, because it can't tell where the next one starts.

To limit who may send, set `CORTEX_ALLOWED_SOURCE_CIDRS` to the allowed addresses with commas between them, such as `10.0.0.0/8,192.168.0.0/16`. Cortex drops everything else without an answer.

### Docker log ingest (`CORTEX_DOCKER_*`)

The best way is the host-local cortex agent: on each machine it reads Docker logs from `unix:///var/run/docker.sock` and sends them to Cortex. That way no Docker address has to be open on your network.

`CORTEX_DOCKER_*` is for the older way, the legacy central pull (a compatibility mode). Here the Cortex server itself fetches logs from the Docker addresses of other machines. Many older setups put `docker-socket-proxy` in front of them.

Set `CORTEX_DOCKER_HOSTS` to the machine names, with commas between them. Each becomes `http://<host>:2375`, without encryption. Use it only on a private network you trust.

```env
CORTEX_DOCKER_HOSTS=edgehost,nashost,devhost
```

If `CORTEX_DOCKER_HOSTS` isn't set, Cortex reads `CORTEX_DOCKER_HOSTS_FILE`, the path of an older TOML file with `[[hosts]]` entries.

| Variable | Needed | Default | Secret | What it does |
| --- | --- | --- | --- | --- |
| `CORTEX_DOCKER_INGEST_ENABLED` | no | `false` | no | Turn on the legacy central pull of Docker logs |
| `CORTEX_DOCKER_HOSTS` | yes, when this is on | (none) | no | Machine names with commas between them. Each becomes `http://<host>:2375` |
| `CORTEX_DOCKER_RECONNECT_INITIAL_MS` | no | `1000` | no | First wait before trying a machine again, in milliseconds |
| `CORTEX_DOCKER_RECONNECT_MAX_MS` | no | `30000` | no | Longest wait when it keeps failing, in milliseconds |

The agent and the server first ask Docker for its version with `GET /version`. So with docker-socket-proxy, allow `VERSION` along with the others:

```env
CONTAINERS=1
EVENTS=1
PING=1
VERSION=1
POST=0
```

`CONTAINERS=1` lets everyone who reaches that address read all about your containers, not only the logs. Keep it on a private network you trust, let your firewall pass only Cortex, or put it behind TLS with a sign-in. For a plain `http://` address in the hosts file you also have to set `allow_insecure_http = true`, or Cortex refuses it.

Lines from a container have the source `docker://<host>/<container>/<stream>`. Events such as `create`, `start`, `restart`, `die`, `stop`, `destroy`, `rename` and `oom` have `docker-event://<host>/<container>/<action>` and `facility=docker`.

To test the older way, set `CORTEX_DOCKER_INGEST_ENABLED=true` with a throwaway Docker address, print a unique line in a container, and look for it with `search` or `tail`. The automatic tests cover the agent, and use an imitation of Docker for the older way.

## Push notification text

Cortex sends its messages through Apprise as plain text: alerts, the daily summary, health checks and test messages. They have short lines with labels and one emoji for the state, and need no Markdown or HTML.

A message says what the problem is, what caused it, which part has it and how much was lost. Details that only Cortex needs stay out of it, and the full log stays in Cortex. If a log entry can't be read, the message sends you to Cortex and doesn't show raw JSON.

When sending telemetry keeps failing, for example, you get:

```text
🚨 Recurring error on host-01

Host: host-01
Service: collector

Problem: Exporting failed. Dropping data.
Cause: connection refused
Dropped items: 32

Occurrences: 6
Last seen: 2026-11-07T18:32:27.504Z
```

A message has up to 1,200 characters and a title up to 120. Longer text ends with "...". The daily summary names up to 5 machines and says when there are more. Names with an @ can't ping anyone by accident.

The settings decide which messages go out, from which severity, how often, and when to try again.

## Managed File-Tail Sources

Cortex can follow log files and save each new line like any other log. The list of files is in `<data-dir>/file-tails.json`, next to the database.

Use this for logs that don't reach journald or Docker on their own, such as the access, error and fail2ban logs of SWAG, Authelia's log file, or AdGuard's query log.

In Docker, choose the folder with the logs. Cortex sees it as `/file-tail-root` and can't change it:

```env
CORTEX_FILE_TAIL_LOG_VOLUME=/mnt/user/appdata
```

A file must exist, have a full path, be an ordinary file (not a link), and be in a folder from `CORTEX_FILE_TAIL_ALLOWED_ROOTS`. Keep that to `/file-tail-root` if you can. To allow more, mount the folders read-only and list them, for example `CORTEX_FILE_TAIL_ALLOWED_ROOTS=/file-tail-root,/var/log,/logs`. Cortex always refuses its own folders: `/data`, `/cortex-home`, `/home/cortex/.ssh` and `/home/cortex/workspace`.

To change the list over REST, send the usual token and also `X-Cortex-Admin-Token: $CORTEX_API_ADMIN_TOKEN`. Over MCP you need `cortex:admin`.

```bash
cortex ingest filetail add /file-tail-root/swag/log/nginx/access.log \
  --facility local4

cortex ingest filetail add /file-tail-root/swag/log/nginx/error.log \
  --id swag-error \
  --facility local4 \
  --severity warning

cortex ingest filetail add /file-tail-root/swag/log/fail2ban/fail2ban.log \
  --facility local5

cortex ingest filetail add /file-tail-root/authelia/logs/authelia.log \
  --facility local5

cortex ingest filetail add /file-tail-root/adguard/var/data/querylog.json \
  --id adguard-query \
  --facility local6
```

The ID and the tag come from the file name in lower case. Without `--host`, the lines belong to `file-tail-<id>`, never to the server or the container. Pass `--host` when the file belongs to a real machine and you want to find it there.

Cortex starts at the end of the file, so adding one doesn't pull in years of old logs. `--from-start` reads what is already there. After that it remembers where it was, also over a restart, follows a file that is renamed and made again, and starts at the top when a file is emptied. A line can be as long as `CORTEX_MAX_MESSAGE_SIZE`. Each line keeps the ID, tag and file name. Only an admin sees the full path. A change you make over the command line, REST or MCP takes effect on its own.

### Host-agent file tails

The agent on another machine has its own list of files, `CORTEX_AGENT_FILE_TAILS`. Each entry has the form `PATH:TAG`. The first time, the agent starts at the end of the file. After a restart it goes on where it was.

It remembers that in `file-tail-<source-hash>.json`, next to the file it keeps for syslog. Keep that folder when you install the agent again. The name depends on the machine, the server's address, the file and the tag, so if you change one of them, the agent starts over with a new file.

The agent writes each record down before it sends it, and removes it only when the server has confirmed it. It tries again when the server doesn't answer. If a log file was replaced, it looks for the old one nearby. When it can't find it, or the file was cut short, it reports a gap. It notices most rewritten files, but doesn't compare the whole file.

Entries that aren't right are refused before anything is sent. If the server refuses a record for good, the agent stops with that file, keeps the record and reports `file_tail_delivery_operator_action_required`. Fix the settings of the file or the server and restart the agent. If the file it keeps its place in is damaged, it keeps that for you to look at and doesn't start over. A record can be up to 64 KiB. For a longer one, it reports that something was left out.

### Web, REST and MCP address

| Variable | Needed | Default | Secret | What it does |
| --- | --- | --- | --- | --- |
| `CORTEX_HOST` | no | `127.0.0.1` | no | Address for the web page, REST and MCP. The default is this machine only. Any other needs `CORTEX_TOKEN`, OAuth, or both settings that say a gateway you trust does the sign-in |
| `CORTEX_PORT` | no | `3100` | no | Port for the web page, REST and MCP |
| `CORTEX_TOKEN` | no | (none) | **yes** | The token for `/mcp`, for everything agents and OpenTelemetry send (`/v1/logs`, `/v1/metrics`, `/v1/traces`), and for `/health/full`. Make one with `openssl rand -hex 32`. A request can hold 4 MiB of logs, or 8 MiB of metrics or traces. OAuth works without it. If other machines can reach Cortex, it needs this or another sign-in to start. Once it is set, it is always checked, also for calls from this machine. Nothing is checked only when Cortex listens on this machine alone with no token and no OAuth, or when `CORTEX_NO_AUTH=true` turns the check off. REST has its own tokens. |
| `CORTEX_TRACE_OTLP_ENDPOINT` | no | (disabled) | no | Lets Cortex record traces of its own requests. Set it as a real environment variable to `http://127.0.0.1:3100/v1/traces`, with your `CORTEX_PORT`. It also needs `CORTEX_TOKEN` and `CORTEX_TRACE_HOST_NAME` there, and sends the token along. A trace holds only the method, the kind of address and the status: no address, search words, headers or content. Health checks and the OpenTelemetry addresses are left out. No logs are sent. |
| `CORTEX_TRACE_HOST_NAME` | when traces are on | (none) | no | The name of this machine in those traces. Set it as a real environment variable. |
| `CORTEX_TRACE_SAMPLE_RATIO` | no | `0.1` | no | The share of requests to record, from `0` to `1`. Set it to `1` for a test, and back afterwards. |
| `CORTEX_ALLOWED_HOSTS` | no | (none) | no | More names under which Cortex may be reached, with commas between them |
| `CORTEX_ALLOWED_ORIGINS` | no | (none) | no | Web pages that may talk to Cortex from a browser, with commas between them |

### REST (`CORTEX_API_*`)

REST is **always on**, under `/api/*` at the same address, and has its own token. The server doesn't start without one. `cortex setup repair` makes one if it is missing.

| Variable | Needed | Default | Secret | What it does |
| --- | --- | --- | --- | --- |
| `CORTEX_API_TOKEN` | yes | (none) | **yes** | The token for `/api/*`. The server needs it to start |
| `CORTEX_API_ADMIN_TOKEN` | for admin changes over REST | (none) | **yes** | A second token, sent as `X-Cortex-Admin-Token`, for admin changes: `/api/file-tails`, `/api/sessions/prune-checkpoints`, `/api/db/integrity/background`, `/api/db/checkpoint`, `/api/db/vacuum`, and `/api/db/backup`. You still need the usual token too. |

### Which AI judges sessions (`CORTEX_LLM`)

When you ask Cortex to judge a skill, an MCP tool, a hook or a session, it runs an AI on your own machine. `CORTEX_LLM` picks which: `codex` (the default, through the Codex app server) or `gemini` (Gemini CLI). To always use one model, add it: `codex/gpt-5.5` or `gemini/gemini-3.1-flash-lite-preview`. You can put it in `~/.cortex/.env`. An environment variable wins over that file.

A model in `CORTEX_LLM` wins over `--model`. If you name no model at all, Codex uses its own default and Gemini uses `gemini-3.1-flash-lite-preview`. If the value is empty or not one of these, the command fails and doesn't try another. With `--no-llm` you need none of this. The older `CORTEX_CODEX_MODEL` and `CORTEX_HEADLESS_GEMINI_MODEL` are ignored, so move the model into `CORTEX_LLM`.

Both run in their own temporary home folder. For Codex, Cortex links your real `auth.json` into it, so a renewed sign-in is kept, and never copies an older sign-in over a newer one. On Windows, that needs Developer Mode or the right to make file links. Codex runs without tools, shell or web access, and Cortex stops it if it tries to use any. Your Codex has to be new enough to support `thread/start.environments`. For Gemini, Cortex copies its sign-in files and turns off MCP servers, hooks and context files.

| Variable | Needed | Default | Secret | What it does |
| --- | --- | --- | --- | --- |
| `CORTEX_LLM` | no | `codex` | no | Which AI, and the model if you like: `codex[/MODEL]` or `gemini[/MODEL]` |
| `CORTEX_CODEX_CMD` | no | `codex` | no | The Codex program, as a name or path |
| `CORTEX_CODEX_HOME` | no | `$CODEX_HOME` or `$HOME/.codex` | maybe | Full path of the folder with Codex's `auth.json` |
| `CORTEX_HEADLESS_GEMINI_CMD` | no | `gemini` | no | The Gemini CLI program, as a name or path |
| `CORTEX_HEADLESS_GEMINI_HOME` | no | `$HOME` | maybe | Full path of the home folder with Gemini's `.gemini` sign-in files |
| `CORTEX_LLM_COMPLETION_TIMEOUT_SECS` | no | none | no | **No longer used.** Set `[llm].timeout_secs` instead. |

### Limits for that AI (`CORTEX_LLM_*`, `[llm]`)

The same limits count for `ai_assess`, `skill_assess`, `mcp_assess` and `hook_assess`: how many run at once, how many a minute and an hour, how long one may take, and how much text goes in and out. When one kind keeps failing, Cortex pauses it. Every try is written down, also a refused one. See them with `cortex sessions llminvocations`, `GET /api/sessions/llm-invocations` or the MCP action `llm_invocations`. The code is in `src/app/llm_runner.rs`.

Only one runs at a time. If you start a second `cortex sessions assess` while the first is busy, it is refused. To run more at once, raise `[llm].max_concurrent` and `[llm].max_per_action_concurrent`.

| Variable | Needed | Default | Secret | What it does |
| --- | --- | --- | --- | --- |
| `CORTEX_LLM_ENABLED` | no | `true` | no | `false` refuses every run. They are still written down, as `disabled` |

The other limits have no environment variable. Set them in the `[llm]` part of `config.toml`, as in the example at the top, which shows the defaults: `max_concurrent`, `max_per_action_concurrent`, `max_invocations_per_minute`, `max_invocations_per_hour`, `failure_threshold`, `cooldown_secs`, `timeout_secs`, `max_prompt_bytes`, `max_output_bytes`, `background_enrichment_enabled` and `[llm.actions.<name>].enabled`. Each kind is on unless you turn it off. `background_enrich` is the exception: only `background_enrichment_enabled` turns it on, and that is `false`.

### Storage

| Variable | Needed | Default | Secret | What it does |
| --- | --- | --- | --- | --- |
| `CORTEX_DB_PATH` | no | `/data/cortex.db` | no | The SQLite database file |
| `CORTEX_POOL_SIZE` | no | `8` | no | Open database connections, at least 6. 4 are kept for writing, the rest are for reading |
| `CORTEX_SQLITE_PAGE_CACHE_MB` | no | `128` | no | Memory for SQLite's cache in MiB, shared by all connections |
| `CORTEX_SQLITE_MMAP_MB` | no | `256` | no | How much of the file SQLite maps into memory, in MiB. It can count toward the container's memory |
| `CORTEX_HEAVY_READ_CONCURRENCY` | no | `1` | no | How many large questions run at once |
| `CORTEX_WAL_CHECKPOINT_MB` | no | `256` | no | From which size in MiB SQLite's write-ahead log is tidied up |
| `CORTEX_RETENTION_DAYS` | no | `90` | no | Days that logs and the record of AI runs are kept. Cleanup runs every hour. 0 keeps them forever |

### How big the database may get

| Variable | Needed | Default | Secret | What it does |
| --- | --- | --- | --- | --- |
| `CORTEX_MAX_DB_SIZE_MB` | no | `1024` | no | The most data in the database, in MB. Above it, the oldest logs are deleted. 0 means no limit. The `-wal` file with recent writes doesn't count, so leave spare room on the disk |
| `CORTEX_RECOVERY_DB_SIZE_MB` | no | `900` | no | Cleanup goes on until the database is this small. Has to be less than the limit |
| `CORTEX_MIN_FREE_DISK_MB` | no | `0` | no | Least free disk space in MB, **off by default**. Below it, Cortex stops saving. It doesn't delete anything |
| `CORTEX_RECOVERY_FREE_DISK_MB` | no | `0` | no | Cortex saves again when this much is free. Has to be more than the minimum |
| `CORTEX_CLEANUP_INTERVAL_SECS` | no | `60` | no | Seconds between 2 checks, at least 5 |
| `CORTEX_CLEANUP_CHUNK_SIZE` | no | `2000` | no | Lines deleted in one go, from 1 to 1,000,000 |
| `CORTEX_ERR_FLOOR_WINDOW_HOURS` | no | `24` | no | Errors and worse from this many last hours aren't deleted to make room. 0 turns that off |
| `CORTEX_ERR_FLOOR_PER_SOURCE_CAP` | no | `10000` | no | At most this many of them for each sender. 0 turns that off |

### Cortex's own log

| Variable | Needed | Default | Secret | What it does |
| --- | --- | --- | --- | --- |
| `RUST_LOG` | no | `info` | no | How much Cortex writes about its own work, such as `debug`, `trace` or `cortex=debug,tower_http=info` |

### Container

| Variable | Needed | Default | Secret | What it does |
| --- | --- | --- | --- | --- |
| `CORTEX_UID` | no | `1000` | no | User ID in the container |
| `CORTEX_GID` | no | `1000` | no | Group ID in the container |
| `CORTEX_FILE_TAIL_GROUP` | no | `adm` | no | An extra group, so that Cortex can read log files in `/file-tail-root`. Use a group number if the group on your machine is another |
| `CORTEX_RECEIVER_PORT` | no | `1514` | no | Syslog port on your machine |
| `CORTEX_PORT` | no | `3100` | no | Web, REST and MCP port on your machine |
| `CORTEX_MCP_BIND` | no | `127.0.0.1` | no | Which address of your machine that port is open on. The default is this machine only. Set `0.0.0.0` only together with `CORTEX_TOKEN` |
| `CORTEX_DATA_VOLUME` | no | `cortex-data` | no | Docker volume for `/data` |
| `CORTEX_BACKUP_DIR` | no | `${HOME}/.cortex/backups` | no | Folder on your machine for the scheduled backups, seen as `/backups` |
| `CORTEX_HOME_VOLUME` | no | `~/.cortex` | no | Cortex's folder with the settings and the inventory, seen as `/cortex-home` |
| `CORTEX_SSH_VOLUME` | no | `~/.cortex/ssh` | no | Folder with an SSH key just for the inventory, seen read-only as `/home/cortex/.ssh`. Never use your own `~/.ssh`, see [SECURITY.md](SECURITY.md) |
| `CORTEX_VERSION` | no | current release | no | The version that `docker-compose.prod.yml` uses |
| `DOCKER_NETWORK` | no | `cortex` | no | Name of the Docker network |

## Storage budget behavior

Two limits look alike but work differently:

1. **Size of the database** (on by default). Above `max_db_size_mb`, Cortex deletes the oldest logs until the database is smaller than `recovery_db_size_mb`. It keeps recent errors, as set with `err_floor_window_hours` and `err_floor_per_source_cap`. If that doesn't free enough, it stops saving new logs until there is room.
2. **Free space on the disk** (off by default). When something else fills the disk, deleting Cortex's logs wouldn't solve it. So Cortex only **stops saving**, and goes on when more than `recovery_free_disk_mb` is free.

Cortex checks both every `cleanup_interval_secs` seconds (60 by default). Deleting logs that are too old is separate and happens every hour.

To turn all of this off, set `max_db_size_mb` and `min_free_disk_mb` and both of their recovery values to 0.

## SQLite migration upgrades

When you start a new version, Cortex changes the layout of the database if it needs to. That is usually quick. With a large database it can take a while, and until it is done, Cortex takes in no logs and `/health` doesn't answer. Its log shows `Migration N: starting ...` and, at the end, how long it took.

**Once, a full clean-up.** A database from an old version, not yet set to `auto_vacuum=INCREMENTAL`, gets a full `VACUUM` at the first start. With a large database that takes minutes, and the log says so clearly. It happens only once.

Before you update a large database:

1. Stop the busiest senders if you can't afford to lose lines.
2. Make a backup with `cortex db backup`, `scripts/backup.sh` or `sqlite3 /data/cortex.db ".backup /data/cortex-before-update.db"`.
3. Start the new version and follow its log, for example with `docker compose logs -f cortex`.
4. Wait until `curl -sf http://localhost:3100/health` answers.
5. Run `cortex stats --json` and check that `total_logs` and the sizes look right and that `write_blocked` is false.

To give up and go back, stop the new version first, then put the backup back and start the old one. [RELEASE.md](RELEASE.md) has the full checklist.

## Validation rules

Cortex checks these when it starts:

- `CORTEX_POOL_SIZE` is at least 6.
- `CORTEX_SQLITE_PAGE_CACHE_MB` is more than 0, and it and `CORTEX_SQLITE_MMAP_MB` aren't too large for SQLite.
- `CORTEX_HEAVY_READ_CONCURRENCY` is more than 0.
- `CORTEX_WAL_CHECKPOINT_MB` is more than 0. With either storage limit on, Cortex tidies the write-ahead log when it reaches this size. A long question can delay that, so it can get larger for a while. With both limits off, SQLite does it on its own.
- `recovery_db_size_mb` is more than 0 and less than `max_db_size_mb`, when that limit is on.
- `recovery_free_disk_mb` is more than `min_free_disk_mb`, when that limit is on.
- `cleanup_interval_secs` is at least 5.
- `cleanup_chunk_size` is from 1 to 1,000,000.
- `err_floor_per_source_cap` is more than 0 when `err_floor_window_hours` is set.
- `CORTEX_API_TOKEN` is set.
- `CORTEX_RECEIVER_HOST` and `CORTEX_HOST` contain no colon, because the port has its own setting.
- `CORTEX_ALLOWED_HOSTS` may contain a port, to match what a reverse proxy sends.
- `CORTEX_DOCKER_HOSTS` has at least one name when the older Docker mode is on, and no name twice.

## Plugin deployment

The Claude Code plugin connects to your running Cortex server over HTTP. When you install it, it asks for:

| Field | Secret | What it is |
| --- | --- | --- |
| `server_url` | no | The address of your server, such as `https://cortex.example.com` |
| `api_token` | yes | The token the plugin signs in with. The server checks it unless `no_auth=true` |
| `no_auth` | no | No sign-in. If other machines can reach the server, it also needs `CORTEX_TRUSTED_GATEWAY_NO_AUTH=true` |
| `is_server` | no | Whether Cortex runs in Docker on this machine |

They are filled in where `plugins/install-cortex/.mcp.json` says `${user_config.*}`. [plugin/CONFIG.md](plugin/CONFIG.md) has the other fields.

## .env.example conventions

For people who change that file:

- Keep settings that belong together in one part, with a comment above it.
- In each part, put the ones you need first.
- Never put a real secret in it. Use an example that explains itself.
- The file is `.env.example` in the main folder.
