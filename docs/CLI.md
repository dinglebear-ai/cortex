---
title: "Cortex on the command line"
created: 2026-05-07
updated: 2027-01-02
---

# Cortex on the command line

With the `cortex` command you can ask questions, collect data and look after your server. `cortex --help` lists the commands, and `cortex <command> --help` explains one. This page tells you more about each.

Questions go to one of two places:

- **The database on this machine.** This is what happens unless you say otherwise.
- **A Cortex server over REST.** Use `--http` or `CORTEX_USE_HTTP=true`, with `CORTEX_URL` and `CORTEX_API_TOKEN`. `--server` and `--token` do the same for one command.

Both give the same answers. The `compose` commands talk to Docker directly and don't open the database.

A question doesn't start a server. To collect logs, `cortex serve mcp` has to run somewhere.

## `cortex setup heartbeatagent`

```bash
cortex setup heartbeatagent install [--json]
cortex setup heartbeatagent check [--json]
cortex setup heartbeatagent remove [--json]
```

On a Mac, this sets up the agent that sends the machine's data to your server. You have to be logged in on the Mac's own screen. The [Mac agent guide](SETUP.md#10-macos-heartbeat-agent) covers what it can collect, its files, how to repair, update or remove it, and how to check that data arrives. `CORTEX_HEARTBEAT_TOKEN` lets it send data. `CORTEX_API_TOKEN` only allows questions.

## Breaking Command Migration

Version 3.0 renamed many commands. The old names no longer work, but tell you the new one.

| Old command | New command |
| --- | --- |
| `cortex ai ...` | `cortex sessions ...` |
| `cortex source-ips ...` | `cortex hosts sources ...` |
| `cortex silent-hosts ...` | `cortex hosts silent ...` |
| `cortex service logs SERVICE ...` | `cortex compose logs SERVICE ...` |
| `cortex deploy ...` | `cortex setup deploy ...` |
| `cortex errors ...` | `cortex analysis errors ...` |
| `cortex incident ...` | `cortex analysis incident ...` |
| `cortex patterns ...` | `cortex analysis patterns ...` |
| `cortex anomalies ...` | `cortex analysis anomalies ...` |
| `cortex compare ...` | `cortex analysis compare ...` |
| `cortex correlate --reference-time ...` | `cortex correlate events --reference-time ...` |
| `cortex correlate-state ...` | `cortex correlate state ...` |
| `cortex topic-correlate ...` | `cortex correlate topic ...` |
| `cortex host-state ...` | `cortex state host ...` |
| `cortex fleet-state ...` | `cortex state fleet ...` |
| `cortex clock-skew ...` | `cortex state clockskew ...` |
| `cortex ingest-rate ...` | `cortex stats ingestrate ...` |
| `cortex sig ...` | `cortex alerts signatures ...` |
| `cortex notify ...` | `cortex alerts notifications ...` |
| `cortex shell ...` | `cortex ingest shell ...` |
| `cortex agent-command ...` | `cortex ingest shell agent ...` |
| `cortex inventory ...` | `cortex ingest inventory ...` |
| `cortex file-tail ...` | `cortex ingest filetail ...` |

Over REST, `/api/ai/*` is gone too. Use `/api/sessions/*`.

## Configuration

The command line reads the same [settings](CONFIG.md#configuration-precedence) as the server. For questions to the database on this machine, one matters:

```bash
CORTEX_DB_PATH=/data/cortex.db
```

`CORTEX_TOKEN` isn't used here, because that is for AI apps and for sending data.

## `cortex ingest`

These commands bring data in: shell history, commands that AI agents ran, the list of what you run, and log files. They also show how syslog and Docker collection are set.

### `cortex ingest filetail`

Choose the log files that Cortex follows. The list is in `file-tails.json`, next to the database. A running server picks up changes on its own.

```bash
cortex ingest filetail list [--json]
cortex ingest filetail status [--json]
cortex ingest filetail add PATH [--id ID] [--tag TAG] [--host HOST] [--facility FACILITY] [--severity SEVERITY] [--from-start] [--json]
cortex ingest filetail remove ID [--json]
cortex ingest filetail enable ID [--json]
cortex ingest filetail disable ID [--json]
```

The same is possible with the MCP action `file_tails` and with REST `POST /api/file-tails`. With `--http` you need both `CORTEX_API_TOKEN` and `CORTEX_API_ADMIN_TOKEN`, which is sent as `X-Cortex-Admin-Token`.

`add` takes the ID and the tag from the file name, files the lines under `file-tail-<id>`, and starts at the end of the file. Pass `--host` when the file belongs to a real machine and you want to find it there. `--from-start` reads what is already in the file.

### `cortex ingest syslog`

See how Cortex is set to listen for syslog. This starts nothing and sends nothing.

```bash
cortex ingest syslog status [--json]
cortex ingest syslog test
```

`test` doesn't work yet and says so.

### `cortex ingest docker`

See how Docker collection is set. The addresses of other machines aren't shown.

```bash
cortex ingest docker status [--json]
cortex ingest docker sources [--json]
```

## Output

You get short, readable text. Add `--json` for the full answer in the same form as MCP and REST.

```bash
cortex stats --json
cortex search 'error AND nginx' --limit 5 --json
```

## Commands

### `cortex search`

Search all logs. Without `--limit` you get 50 lines.

```bash
cortex search "oom killer"                       # 50 lines
cortex search 'error AND nginx' --host proxy --limit 10
cortex search --grep "smoke-test" --since 1h     # exactly this text, last hour
```

Flags:

| Flag | What it does |
| --- | --- |
| the search words | What to look for, in SQLite's FTS5 search language (`AND`, `OR`, `"exact words"`) |
| `--grep TEXT` | Exactly this text, also with dashes and dots. Use this or search words, not both |
| `--host HOST` | Only this machine, by the name it gives itself |
| `--source SOURCE` | Only this source, such as `10.0.0.5:514` or `docker://...` |
| `--severity LEVEL` | Only this severity: `emerg`, `alert`, `crit`, `err`, `warning`, `notice`, `info`, `debug` |
| `--app APP` | Only this app |
| `--since TIME` | From when: `1h`, `2d`, `yesterday` or a full time (RFC3339) |
| `--until TIME` | Until when, in the same forms |
| `--limit N` | How many lines at most (50 unless you say otherwise) |
| `--json` | Answer as JSON |

### `cortex tail`

Show the newest lines. A word without a flag is the name of a machine. Without `-n` you get 50 lines.

```bash
cortex tail                       # the 50 newest lines of all machines
cortex tail devhost                # only from devhost
cortex tail nas --app kernel -n 100
```

Flags:

| Flag | What it does |
| --- | --- |
| `HOST` | The same as `--host` |
| `-n N`, `--limit N` | How many lines (50 unless you say otherwise) |
| `--host HOST` | Only this machine, by the name it gives itself |
| `--source SOURCE` | Only this source, such as `10.0.0.5:514` or `docker://...` |
| `--app APP` | Only this app |
| `--json` | Answer as JSON |

### `cortex analysis errors`

Count errors and warnings for each machine. Without `--since`, it looks at the last hour.

```bash
cortex analysis errors                     # last hour
cortex analysis errors --since 6h --limit 50
cortex analysis errors --since 2026-01-01T00:00:00Z --until 2026-01-02T00:00:00Z --json
```

Flags:

| Flag | What it does |
| --- | --- |
| `--since TIME` | From when: `1h`, `6h`, `yesterday` or a full time (RFC3339). Otherwise the last hour |
| `--until TIME` | Until when, in the same forms |
| `--json` | Answer as JSON |

### `cortex hosts`

List all machines that sent something, how much, and when last.

```bash
cortex hosts
cortex hosts --json
```

### `cortex ingest inventory`

Collect the list of what you run, or see how the last collection went. It is kept in `~/.cortex/inventory`.

```bash
cortex ingest inventory refresh --json
cortex ingest inventory status --json
```

`refresh` looks at this machine, Docker, Compose files, reverse proxies, Unraid, Tailscale, UniFi, media services and the project folders you named. It removes secrets before it saves anything. If a password for one service is missing, you get a warning and the rest still works. `status` only reads the result and doesn't open the database.

When the server does the collecting, it also adds the result to the map, every 5 minutes and when a local Compose or proxy file changes. `CORTEX_INVENTORY_REMOTE_DOCKER_EVENTS=true` makes it follow Docker on other machines over SSH too.

### `cortex sessions`

List your AI sessions, grouped by project.

```bash
cortex sessions --project /home/you/projects/cortex --limit 20
```

Flags:

| Flag | What it does |
| --- | --- |
| `--project PATH` | Only this project folder |
| `--tool TOOL` | Only this AI app: `claude`, `codex` or `gemini` |
| `--host HOST` | Only this machine |
| `--since TIME` | From when, as a full time (RFC3339) |
| `--until TIME` | Until when |
| `--limit N` | How many at most |
| `--json` | Answer as JSON |

### `cortex sessions page`

Read one chat, page by page. Take the 4 values from `cortex sessions --json`:

```bash
cortex sessions page --project PATH --tool TOOL --session-id ID --host HOST --json
```

While `has_more` is true, pass `next_cursor` with `--cursor` to get the next page. A page has up to 200 entries. Over REST, a cursor works only for the sign-in that got it.

### `cortex sessions search`

Search the text of your AI chats. The best matches come first, grouped by session.

```bash
cortex sessions search authentication --tool claude --limit 10
```

With very many matches, Cortex groups only the newest ones and says so. To get them all, narrow the search with `--project`, `--tool`, `--since` or `--until`. In JSON, `candidate_window_truncated` and `truncated` tell you, along with `total_candidates`, `candidate_rows` and `candidate_cap`.

### `cortex sessions abuse`

Find moments in your chats where someone swore at the AI or got frustrated, with the lines around them.

```bash
cortex sessions abuse --project /home/you/projects/cortex --limit 10 --before 3 --after 3
cortex sessions abuse --tool codex --term dang --term heck --json
```

It uses a built-in list of words and shows 2 lines before and after each. With `--term WORD`, as often as you like, you use your own words in place of that list. JSON has `candidate_rows`, `candidate_cap`, `candidate_window_truncated`, `truncated` and `matches[].{term,entry,before,after}`.

### `cortex sessions incidents`

Group those moments and give each group a score.

```bash
cortex sessions incidents --project /home/you/projects/cortex --limit 10
cortex sessions incidents --tool codex --term dang --term heck --json
```

`--window-minutes` sets how close together they have to be. JSON has `total_incidents`, `candidate_rows`, `candidate_cap`, `candidate_window_truncated`, `truncated` and `incidents[]`.

### `cortex sessions investigate`

Show everything around the worst of them, without using an AI.

```bash
cortex sessions investigate --project /home/you/projects/cortex --limit 3
cortex sessions investigate --correlation-window-minutes 15 --json
```

For each, you get the chat lines, what came before and after, and what your machines logged at the time, with warnings and errors apart. It covers up to 10 at a time.

### `cortex sessions assess`

Let an AI write a short report about one of them. `CORTEX_LLM` picks the AI.

```bash
cortex sessions incidents --limit 10
cortex sessions assess inc-f9a1d8e70cad13e6 --limit 3
CORTEX_LLM=gemini/gemini-3.1-flash-lite-preview cortex sessions assess inc-f9a1d8e70cad13e6 --json
cortex sessions assess inc-f9a1d8e70cad13e6 --dry-run
```

This works only on your own machine, not with `--http`, because it starts that AI there. You can use any ID from `cortex sessions incidents`, also one that `investigate` doesn't show.

`--dry-run` shows what would be sent and starts no AI. It is still written down, as `dry_run`, and prints `invocation_id`, `prompt_bytes`, `evidence_counts` and `would_exceed_prompt_limit`.

### `cortex sessions llminvocations`

List every time Cortex ran an AI or refused to, test runs included.

```bash
cortex sessions llminvocations --limit 20
cortex sessions llminvocations --action ai_assess --status error --json
cortex sessions llminvocations --since 2026-06-01 --json
```

All flags are optional: `--since`, `--action` (such as `ai_assess`), `--status` (`running`, `success`, `error`, `dry_run`, `denied`) and `--limit` (50 unless you say otherwise, up to 500). Over MCP this needs `cortex:admin`.

### `cortex sessions skills`

List which skills your AI apps used.

```bash
cortex sessions skills --project cortex --limit 20
cortex sessions skills --skill troubleshoot --since 1h --json
```

Cortex reads this from Claude's `attributionSkill` field and Codex's `<skill><name>` tags. All flags are optional: `--skill`, `--plugin`, `--tool`, `--project`, `--session-id`, `--host`, `--since`, `--until` and `--limit` (50 unless you say otherwise, up to 500). Over MCP this needs `cortex:read`.

### `cortex sessions skills backfill`

Look for skills in chats that were saved before Cortex could recognize them.

```bash
cortex sessions skills backfill --since 30d --limit 10000 --dry-run
cortex sessions skills backfill --limit 50000
```

- `--since` starts at a certain time.
- `--limit` is the number of lines to look at: 10,000 unless you say otherwise, up to 1,000,000.
- `--dry-run` counts and saves nothing. It still reads the chat files.

You can run it again safely: what is already there isn't added twice. The one exception is a chat file that someone edited in place, which can give a second entry for the same line. Only one can run at a time, a second one stops with "already running". It works only on the machine with the database, not over REST.

For Codex, everything it needs is in the database. For Claude, it reads the original chat file again, with the path and line number that were saved. `source_unavailable` counts the lines where that didn't work: saved by an old version without the path, or the file was deleted, cut short or rewritten. They are skipped. That is normal for old chats, and nothing can bring them back. If it happens with many new ones, the chat folder has probably moved, so check that `ai_transcript_path` still points to a file. `RUST_LOG=debug` shows the reason for each line.

### `cortex sessions mcpevents`

List which MCP tools your AI apps called.

```bash
cortex sessions mcpevents --project cortex --limit 20
cortex sessions mcpevents --mcp-server labby --since 1h --json
```

Cortex reads this from Claude's `tool_use` and `tool_result` and Codex's `function_call` and `function_call_output`, when the name has the form `mcp__<server>__<tool>`. All flags are optional: `--tool-name`, `--mcp-server`, `--mcp-tool`, `--tool`, `--project`, `--session-id`, `--host`, `--is-error`, `--since`, `--until` and `--limit` (50 unless you say otherwise, up to 500). Over MCP this needs `cortex:read`.

### `cortex sessions mcpevents backfill`

Look for MCP tools in chats that were saved before Cortex could recognize them.

```bash
cortex sessions mcpevents backfill --since 30d --limit 10000 --dry-run
cortex sessions mcpevents backfill --limit 50000
```

`--since`, `--limit` and `--dry-run` work as for [skills](#cortex-sessions-skills-backfill). It reads the original text in the database, so it doesn't need the chat files. You can run it again safely. Only one can run at a time, and only on the machine with the database.

### `cortex sessions mcpincidents`

Group failed or troublesome calls by server, tool, AI app, project, session, machine and time.

```bash
cortex sessions mcpincidents --mcp-server labby --since 7d
cortex sessions mcpincidents --mcp-tool search --min-score 35 --json
```

### `cortex sessions mcpinvestigate`

Show everything around the trouble with one MCP server or tool.

```bash
cortex sessions mcpinvestigate labby
cortex sessions mcpinvestigate labby --since 7d --all --limit 5
```

### `cortex sessions hookincidents`

List hooks that failed or caused trouble. Name one hook, or leave it out to see all.

```bash
cortex sessions hookincidents
cortex sessions hookincidents format-on-save --since 7d
```

### `cortex sessions hookinvestigate`

Show everything around the trouble with one hook.

```bash
cortex sessions hookinvestigate format-on-save
cortex sessions hookinvestigate --incident-id INCIDENT_ID
```

### `cortex sessions mcpassess`

Let an AI judge how well an MCP server or tool works for you. It works like [`cortex sessions assess`](#cortex-sessions-assess), with the same [limits](CONFIG.md#limits-for-that-ai-cortex_llm_-llm). `--no-llm` shows what Cortex found without using an AI.

```bash
cortex sessions mcpassess labby --no-llm
```

`cortex assess skill`, `cortex assess abuse` and `cortex assess hooks` do the same for skills, for moments of frustration and for hooks.

### `cortex sessions blocks`

Show how much you used AI apps, in blocks of 5 hours (UTC).

```bash
cortex sessions blocks --project /home/you/projects/cortex
```

Without `--since` you get the last 30 days, and never more than 1,000 blocks. `total_blocks` and `truncated` in JSON say whether some are missing.

### `cortex sessions context`

Sum up what happened in one project.

```bash
cortex sessions context --project /home/you/projects/cortex --limit 5
```

You get up to 20 recent entries, each cut to 256 characters.

### `cortex sessions correlate`

See what your machines logged while an AI session was going on.

```bash
cortex sessions correlate --project /home/you/projects/cortex --limit 5
cortex sessions correlate --ai-query deploy --log-query container --window-minutes 10 --severity-min warning --json
```

Cortex takes lines from your chats and looks for logs of machines, Docker, OpenTelemetry and syslog from around the same time. The chats themselves aren't repeated.

### `cortex sessions tools`

List the AI apps Cortex has chats from, with counts.

```bash
cortex sessions tools --json
```

Up to 100. `total_tools` and `truncated` in JSON say whether some are missing.

### `cortex sessions projects`

List the projects Cortex has chats from, with counts.

```bash
cortex sessions projects --tool claude
```

Up to 200. `total_projects` and `truncated` in JSON say whether some are missing.

### `cortex sessions index`

Read AI chats from this machine into Cortex: all known folders, or one with `--path`.

```bash
cortex sessions index
cortex sessions index --path ~/.claude/projects
cortex sessions index --since 2026-05-14T00:00:00Z
cortex sessions index --path ~/.codex/sessions --force
cortex sessions index --path ~/.gemini/tmp
```

The known folders are `~/.claude/projects`, `~/.codex/sessions`, `~/.codex/worktrees`, `~/.gemini/tmp` and the 2 [Antigravity folders](SETUP.md#ai-transcript-roots). `--path` can be one of them, a folder inside, or one `.jsonl` file anywhere. Cortex refuses `/`, your home folder and its own source folder, and skips links.

It reads only chat files and counts the others. Gemini chats come from `~/.gemini/tmp/*/chats/session-*.json`. If such a file doesn't name its project, it is filed under `gemini://project/<hash>`. If the database is full and can't be cleaned up, reading stops.

`--since TIME` skips files that haven't changed since then. `--force` removes what was saved from a file and reads it again. Use it after an update that reads chats better or removes secrets better.

### `cortex sessions add`

Read one chat file.

```bash
cortex sessions add --file ~/.claude/projects/example/session.jsonl
cortex sessions add --file ~/.codex/sessions/2026/05/14/session.jsonl --force
```

`--force` reads that file again from the start, without leaving anything twice.

### `cortex sessions watch`

Keep watching the chat folders on this machine, and read new lines as they are written.

```bash
cortex sessions watch
cortex sessions watch --path ~/.claude/projects --no-initial-scan
cortex sessions watch --path ~/.gemini/tmp --no-initial-scan
cortex sessions watch --debounce-ms 750 --settle-ms 500 --max-retries 5 --json
```

Run this on the machine with the chats, not in the container. It follows the same rules as `cortex sessions index`. It waits until a file stops changing before it reads it, and tries again a few times if that fails. To run it in the background, use [`cortex setup sessionswatch`](#cortex-setup-sessionswatch).

### `cortex sessions checkpoints`

See which chat files Cortex read and how far.

```bash
cortex sessions checkpoints --limit 20
cortex sessions checkpoints --errors --json
cortex sessions checkpoints --missing
```

For each file you see its kind, how many lines were saved, when last, whether the file is still there, and the last error.

### `cortex sessions errors`

See the lines of chat files that Cortex couldn't read.

```bash
cortex sessions errors --limit 20
cortex sessions errors --json
```

You see the file, its kind, the line number, the time and a short piece of the line without secrets.

### `cortex sessions prunecheckpoints`

Forget chat files that no longer exist.

```bash
cortex sessions prunecheckpoints --missing --dry-run
cortex sessions prunecheckpoints --missing --limit 100
```

This removes only the notes about missing files and their errors. The chats already saved from them stay.

### `cortex sessions doctor`

Check whether Cortex can read your chats.

```bash
cortex sessions doctor
cortex sessions doctor --json
cortex sessions doctor --strict-permissions --json
```

It shows which database is used, whether the chat folders exist and can be read and written, who owns them, how much was read, how much went wrong and which chat is the newest. Normally it only reports. With `--strict-permissions` it ends with an error when a chat folder is missing, can't be read or written, or belongs to someone else.

### `cortex sessions watchstatus`

See whether the background service that watches your chats is running.

```bash
cortex sessions watchstatus
cortex sessions watchstatus --json
```

It shows whether `cortex-sessions-watch.service` is on, its process, what it starts, and its last log lines.

### `cortex sessions smokewatch`

Test that service for real. Cortex writes a small test chat to `~/.claude/projects`, waits until it shows up in the database, deletes the file, and waits until Cortex forgets it again.

```bash
cortex sessions smokewatch
cortex sessions smokewatch --json
```

`cortex-sessions-watch.service` has to run and use the same `CORTEX_DB_PATH`.

### `cortex ingest shell user`

Read your own shell history into Cortex.

```bash
cortex ingest shell user index --path ~/.zsh_history
cortex ingest shell user index --path ~/.zsh_history --shell zsh --json
cortex ingest shell user atuinindex --path ~/.local/share/atuin/history.db --json
```

It reads zsh history in the form `: <epoch>:<duration>;<command>`, and Atuin's database. Lines without a time are skipped, because Cortex couldn't tell when they ran. Known kinds of secrets are removed first. The lines have `source_kind="shell-history"` and a `source_ip` such as `shell-history://<hostname>/<user>/<shell>`. Cortex remembers how far it read and saves nothing twice.

### `cortex ingest shell agent`

Record the commands that AI agents run, and read them into Cortex or send them to another Cortex with `--server` and `--token`.

```bash
cortex setup shell agent install
export CLAUDE_CODE_SHELL_PREFIX="$HOME/.local/bin/cortex-agent-command-wrapper"

cortex ingest shell agent index --path ~/.local/state/cortex/agent-command.jsonl
cortex ingest shell agent index --path ~/.local/state/cortex/agent-command.jsonl --server https://cortex.example.test --token secret
cortex ingest shell agent wrap --spool ~/.local/state/cortex/agent-command.jsonl -- cargo test
```

The older `cortex ingest agent-command ...` is gone. Use `cortex ingest shell agent index` or `wrap`.

Claude Code runs every command through the program in `CLAUDE_CODE_SHELL_PREFIX`: shell commands, hooks, and MCP servers it starts. Cortex's small wrapper runs the command as usual, with the same input, output and exit code, and then adds one line to a file. It takes care not to wrap itself.

It doesn't record environment variables or what a command prints. It removes known kinds of secrets from the command first: tokens, secret flags and settings, `Authorization` headers, names and passwords in addresses, `curl -u` and private keys. Only you can read the file (`0600`) and its folder (`0700`). Cortex refuses links, and files or folders that others can write to. After reading, it empties the file, so nothing is read twice.

The lines have `source_kind="agent-command"`, `facility` `agent`, the agent's name as `app_name` and `ai_tool`, `event_action="command"`, and a `source_ip` such as `agent-command://<hostname>/<agent>/<session_id>`.

### `cortex setup sessionswatch`

Set up the background service that watches your AI chats, on Linux with systemd.

```bash
cortex setup sessionswatch install
cortex setup sessionswatch check --json
cortex setup sessionswatch remove
```

Install finds the `cortex` program and the database, writes its settings to `~/.config/cortex/`, reads all chats once, and starts `cortex-sessions-watch.service`. It turns off the older timer, so nothing is read twice. It runs on the machine itself and not in the container, because that is where your chats are. When a chat file is deleted, Cortex forgets the file but keeps what it saved from it.

Lines in old chats that can't be read give a warning and don't stop the install. In the JSON answer, `blocking_errors`, `data_quality_warnings`, `service_enabled` and `watcher_healthy` tell a broken service from old chats with problems. To look into the warnings:

```bash
cortex sessions errors --limit 20
cortex sessions checkpoints --errors
cortex sessions index --json
```

Install does stop when the database is full, a command fails, files can't be read or written, or systemd can't start the service.

### `cortex setup debugwrapper`

For people who work on Cortex: make `~/.local/bin/cortex` always run the newest code.

```bash
cortex setup debugwrapper install
cortex setup debugwrapper check --json
cortex setup debugwrapper remove
```

It goes to the source folder, builds with `cargo build --bin cortex` into `.cache/cargo` and starts the result. For everything but the server, it turns Docker collection off and uses a fixed token, so a quick test doesn't start collecting. To use another source folder: `CORTEX_REPO=/path/to/cortex cortex ...`.

### `cortex setup debugcompose`

For people who work on Cortex: make the container use your own code. This manages `~/.cortex/compose/docker-compose.override.yml`.

```bash
cortex setup debugcompose install
cortex setup debugcompose check --json
cortex setup debugcompose remove
```

`docker compose up -d --build` then builds the image `cortex:local-debug` from your source folder. Use `cortex compose ...` where you can, because it finds the right Compose project first. Older setups can still have another `COMPOSE_PROJECT_NAME`.

### `cortex setup doctor`

Run all checks of a setup on a machine where you work on Cortex.

```bash
cortex setup doctor
cortex setup doctor --json
```

It checks the folders, `.env`, the Compose files, the 2 helpers above, whether the chat folders can be read, the background service, and whether the container runs the current code (`scripts/check-runtime-current.sh --allow-local-image`).

### `cortex update`

Update your server and the agents on your other machines. Tell Cortex once where they are:

```bash
cortex update config server --host nashost --home /mnt/cache/appdata/cortex
cortex update config clients --hosts devhost,backuphost,edgehost --target https://cortex.example.invalid --docker
```

This is saved in `~/.cortex/deployments.toml`. A successful `cortex setup deploy remote --home PATH HOST` saves the server too. If you run `cortex update config clients` again, the list of machines is replaced, and a `--target`, `--docker` or `--journald` you leave out stays as it was.

See what would happen first, then update:

```bash
cortex update --dry-run
cortex update
cortex update server --dry-run
cortex update clients --dry-run
cortex update clients
```

`cortex update` does the server first and then the other machines. `clients` and `agents` mean the same: the machines that send data to your server. With `--dry-run`, Cortex connects to each over SSH and looks, but changes nothing.

An update keeps the settings of each agent. If it can't read an agent's token, it stops. Then put the token in a file and use `cortex setup deploy agent --heartbeat-token-file PATH`, so that it doesn't show on the command line.

### `cortex setup deploy`

Install or repair the server in Docker, on this machine or another.

```bash
cortex setup deploy preflight
cortex setup deploy preflight --json
cortex setup deploy local
cortex setup deploy local --dry-run --json
cortex setup deploy remote nashost --dry-run
cortex setup deploy remote --home /mnt/cache/appdata/cortex nashost
cortex setup deploy remote nashost --json
```

- `preflight` and `local --dry-run` only look and change nothing in Docker. `preflight` is the same as `cortex setup check`.
- `local` is the same as `cortex setup repair`. It repairs `~/.cortex/.env`, writes the Compose files again, gets the image, starts it and checks `/health`.
- `remote` does that on another machine over SSH. Without `--dry-run` it replaces `.env`, the Compose file and `config/Dockerfile` in Cortex's folder there. That is `~/.cortex`, or the folder you give with `--home PATH`.

`remote` keeps the settings in `<home>/.env` or in the older `<home>/compose/.env`, except `CORTEX_VERSION`, because the Compose file decides the version. An older `compose/.env` is moved to `<home>/.env`, and the old file stays as `<home>/compose/.env.legacy`. You always have to name the machine. This can't be done over REST or MCP.

### `cortex setup sessionstimer`

An older way to read AI chats in the background: a timer that runs `cortex sessions index` now and then.

```bash
cortex setup sessionstimer install
cortex setup sessionstimer check --json
cortex setup sessionstimer remove
```

Use [`cortex setup sessionswatch`](#cortex-setup-sessionswatch) if you can. It turns this timer off, so nothing is read twice. The timer also runs on the machine itself and not in the container.

### `cortex doctor binary`

Check whether the `cortex` command, the running container and the source code are the same version.

```bash
cortex doctor binary
cortex doctor binary --json
```

You see the program that is running, the `cortex` your shell finds, the version of the source code, the version of the container if Docker runs, and the result of `scripts/check-runtime-current.sh`. If they don't match, the command ends with an error.

To test reading AI chats for real:

```bash
bash scripts/smoke-ai.sh
bash scripts/smoke-ai-mcp.sh
```

The scripts use the program in `CORTEX_BIN`, or else the `cortex` your shell finds, or else a debug build in the source folder.

With `cortex-sessions-watch.service`, you can usually search new chat lines a few seconds after they are written. Cortex removes known kinds of passwords and tokens before it saves them, but it can miss some. Anyone who can read the database or use the MCP tool can read your chats and see where the files are. So don't give access to people who shouldn't.

### `cortex correlate events`

See what all your machines logged around a moment. Give a time, or words with `--query`. With words alone, Cortex finds the AI session that fits best and uses its time. That session is in the answer as `matched_session`.

```bash
cortex correlate events --reference-time 2026-01-01T12:00:00Z --window-minutes 10
cortex correlate events 2026-01-01T12:00:00Z --severity-min err --query timeout --limit 50
cortex correlate events --query "qbittorrent keeps dying"  # finds the time in your AI sessions
```

Flags:

| Flag | What it does |
| --- | --- |
| the time | The moment to look at, as a full time (RFC3339) |
| `--reference-time TIME` | The same. Needed unless you give `--query` |
| `--window-minutes N` | Minutes before and after it |
| `--severity-min LEVEL` | Only this severity and worse |
| `--host HOST` | Only this machine, by the name it gives itself |
| `--source SOURCE` | Only this source, such as `10.0.0.5:514` or `docker://...` |
| `--query FTS` | Only lines with these words. Without a time, also used to find one in your AI sessions |
| `--limit N` | How many lines at most |
| `--json` | Answer as JSON |

### `cortex state host`

See how one machine was doing in its last health report: load, memory, disks and more.

```bash
cortex state host nashost          # the same as --host nashost
cortex state host --host-id host-a --limit 5 --json
```

Flags:

| Flag | What it does |
| --- | --- |
| `HOST` | The same as `--host` |
| `--host-id ID` | The machine's fixed ID from its health reports |
| `--host HOST` | The machine's name, if only one has it |
| `--since TIME` | Only reports from this time on |
| `--limit N` | How many reports (1 unless you say otherwise, up to 100) |
| `--json` | Answer as JSON |

### `cortex state fleet`

See how all your machines are doing, and which are in trouble.

```bash
cortex state fleet
cortex state fleet --exclude-ok --sort freshness --json
```

Flags:

| Flag | What it does |
| --- | --- |
| `--exclude-ok` | Leave out machines that are `ok` |
| `--include-ok` | Show them too (default) |
| `--sort ORDER` | By `pressure` (most trouble first, default), `freshness` or `hostname` |
| `--json` | Answer as JSON |

### `cortex correlate state`

See the logs around a moment next to how the machines were doing then.

```bash
cortex correlate state --reference-time 2026-01-01T12:00:00Z --window-minutes 10
cortex correlate state --reference-time 2026-01-01T12:00:00Z --host nashost --severity-min warning --json
```

Flags:

| Flag | What it does |
| --- | --- |
| `--reference-time TIME` | The moment to look at, as a full time (RFC3339). Needed |
| `--window-minutes N` | Minutes before and after (10 unless you say otherwise, up to 120) |
| `--host HOST` | Only this machine, by ID or name. Without it, several machines |
| `--severity-min LEVEL` | Only this severity and worse (`info` unless you say otherwise) |
| `--limit N` | Lines for each machine (100 unless you say otherwise, up to 500) |
| `--json` | Answer as JSON |

### `cortex entity`

Find a machine, service or other thing on the map. If a name fits several, you get them all to choose from.

```bash
cortex entity host nashost
cortex entity host:nashost --json
cortex entity logical_service plex
cortex entity service_instance nashost/plex
cortex entity --alias-type hostname --alias-key nashost
```

A service has two names: `logical_service` is the service in general (`plex`), and `service_instance` is the one on a certain machine (`nashost/plex`). The older forms `nashost:plex` and `nashost:plex:plex` are refused with `rejected_legacy_shape`.

Flags:

| Flag | What it does |
| --- | --- |
| `TYPE KEY` | The kind and the name |
| `TYPE:KEY` | The same in one word |
| `--alias-type TYPE` | Look for another kind of name, such as `hostname` or `heartbeat_host_id` |
| `--alias-key KEY` | That name |
| `--limit N` | How many to choose from at most |
| `--evidence-sample-limit N` | Changes nothing here |
| `--payload-budget BYTES` | How large the answer may be, about |
| `--json` | Answer as JSON |

### `cortex graph around`

See everything directly connected to one thing on the map, how sure Cortex is of each link, why, and which logs show it.

```bash
cortex graph around host nashost
cortex graph around host:nashost --limit 25
cortex graph around logical_service:plex
cortex graph around service_instance nashost/plex
cortex graph around --entity-id 42 --json
```

Flags:

| Flag | What it does |
| --- | --- |
| `TYPE KEY` | What to look at |
| `TYPE:KEY` | The same in one word |
| `--entity-id ID` | Its number on the map |
| `--alias-type TYPE` | Find it by another kind of name |
| `--alias-key KEY` | That other name |
| `--depth 1` | Only direct links, for now |
| `--limit N` | How many links at most |
| `--evidence-sample-limit N` | Examples of logs for each link |
| `--payload-budget BYTES` | How large the answer may be, about |
| `--json` | Answer as JSON |

### `cortex graph explain`

Get an explanation of how things hang together, step by step, with the logs behind each step. Cortex also says what it doesn't know. When it isn't sure, it doesn't claim that one thing caused another. No AI is used.

```bash
cortex graph explain host nashost
cortex graph explain host:nashost --depth 2 --beam-width 20
cortex graph explain --entity-id 42 --json
```

Flags:

| Flag | What it does |
| --- | --- |
| `TYPE KEY` | What to explain |
| `TYPE:KEY` | The same in one word |
| `--entity-id ID` | Its number on the map |
| `--alias-type TYPE` | Find it by another kind of name |
| `--alias-key KEY` | That other name |
| `--depth N` | How many steps to follow (2 unless you say otherwise, up to 3) |
| `--beam-width N` | How many links to follow from each thing |
| `--max-chains N` | How many explanations at most |
| `--evidence-sample-limit N` | Examples of logs for each link |
| `--payload-budget BYTES` | How large the answer may be, about |
| `--json` | Answer as JSON |

### `cortex graph evidence`

See what is behind one link on the map. Take the number from `graph around` or `graph explain`.

```bash
cortex graph evidence 12345
cortex graph evidence 12345 --json
```

Flags:

| Flag | What it does |
| --- | --- |
| `EVIDENCE_ID` | The number of the evidence |
| `--payload-budget BYTES` | How large the answer may be, about |
| `--json` | Answer as JSON |

The answer never has the whole original log line. If that line was deleted in the meantime, you still see the link and what it was based on, `source_log_summary` is empty, and `missing_source_reason` says why.

### `cortex stats`

See how many logs there are, how big the database is and how much space is left.

```bash
cortex stats
cortex stats --json
```

### `cortex db status`

See the state of the database file.

```bash
cortex db status
cortex db status --json
```

You see its size, free space inside it, the write-ahead log and a few SQLite settings. It doesn't check whether the file is healthy. For that, use `cortex db integrity`.

### `cortex db integrity`

Check whether the database file is healthy. With a large database this takes a while. `--quick` does a shorter check.

```bash
cortex db integrity
cortex db integrity --json
```

If anything isn't `ok`, the command ends with an error.

### `cortex db checkpoint`

Move what is in SQLite's write-ahead log into the database file.

```bash
cortex db checkpoint
cortex db checkpoint --mode full
cortex db checkpoint --mode truncate --json
```

`--mode` is `passive`, `full`, `restart` or `truncate`. If the database is busy, the command ends with an error.

### `cortex db vacuum`

Give unused space in the database file back to the disk.

```bash
cortex db vacuum
cortex db vacuum --pages 5000
cortex db vacuum --full
```

Normally it gives back 1,000 pages at a time. `--full` rewrites the whole file, which can take long with a large database.

### `cortex db backup`

Make a backup that is safe while Cortex is running. It uses the `sqlite3` program.

```bash
cortex db backup
cortex db backup --output ~/.cortex/backups
cortex db backup --output /tmp/syslog-copy.db --json
```

If `--output` is a folder, or you leave it out, the file is named after the date and time. If it ends in something like `.db`, that is the name of the file.

### `cortex compose`

Look after the Cortex container. This doesn't open the database.

```bash
cortex compose doctor
cortex compose status --json
cortex compose pull
cortex compose up
cortex compose restart
cortex compose logs --tail 20
cortex compose down --yes
```

Flags for all of them:

| Flag | What it does |
| --- | --- |
| `--compose-file FILE` | Use this Compose file |
| `--project-dir DIR` | Use this folder |
| `--project-name NAME` | The project's name. Works only together with a file or folder, or with a running container |
| `--service NAME` | The service, `cortex` unless you say otherwise |
| `--container NAME` | The container, `cortex` unless you say otherwise |
| `--json` | Answer as JSON |

Flags for commands that change something:

| Flag | What it does |
| --- | --- |
| `--dry-run` | Only show what would happen |
| `--allow-cwd-target` | Allow the `docker-compose.yml` in the folder you are in |
| `--yes` | Needed for `down` |

Cortex stops when it can't tell for sure which container you mean, when a Compose file is missing, when an old service is in the way, or when another program uses the syslog port. `down` stops only Cortex (`docker compose stop cortex`), not everything else in the project.

## Relationship to MCP

The command line and the MCP tool use the same code underneath, so they give the same answers and follow the same limits. This is which command goes with which action:

| Command | MCP action |
| --- | --- |
| `cortex search` | `search` |
| `cortex filter` | `filter` |
| `cortex tail` | `tail` |
| `cortex analysis errors` | `errors` |
| `cortex hosts` | `hosts` |
| `cortex sessions` | `sessions` |
| `cortex sessions search` | `search_sessions` |
| `cortex sessions abuse` | `abuse` |
| `cortex sessions incidents` | `abuse_incidents` |
| `cortex sessions investigate` | `abuse_investigate` |
| `cortex sessions correlate` | `ai_correlate` |
| `cortex sessions blocks` | `usage_blocks` |
| `cortex sessions context` | `project_context` |
| `cortex sessions tools` | `list_ai_tools` |
| `cortex sessions projects` | `list_ai_projects` |
| `cortex sessions similar` | `similar_incidents` |
| `cortex sessions incidentcontext` | `incident_context` |
| `cortex sessions skills` | `skill_events` |
| `cortex sessions mcpevents` | `mcp_events` |
| `cortex correlate events` | `correlate` |
| `cortex state host` | `host_state` |
| `cortex state fleet` | `fleet_state` |
| `cortex correlate state` | `correlate_state` |
| `cortex apps` | `apps` |
| `cortex artifactevents` | `artifact_evidence` |
| `cortex hosts sources` | `source_ips` |
| `cortex timeline` | `timeline` |
| `cortex analysis patterns` | `patterns` |
| `cortex context` | `context` |
| `cortex get` | `get` |
| `cortex stats ingestrate` | `ingest_rate` |
| `cortex hosts silent` | `silent_hosts` |
| `cortex state clockskew` | `clock_skew` |
| `cortex analysis anomalies` | `anomalies` |
| `cortex analysis compare` | `compare` |
| `cortex alerts signatures` | `unaddressed_errors` |
| `cortex alerts signatures ack` | `ack_error` |
| `cortex alerts signatures unack` | `unack_error` |
| `cortex alerts notifications` | `notifications_recent` |
| `cortex alerts notifications test` | `notifications_test` |
| `cortex stats` | `stats` |
| `cortex compose status` | `compose_status` (shows less, and changes nothing) |
| `cortex compose doctor` | `compose_doctor` (shows less, and changes nothing) |

`help` exists only as an action. The commands that change the container (`up`, `down`, `restart`, `pull`) and `logs` exist only on the command line. Over MCP, actions that change something, such as `ack_error`, `unack_error` and `notifications_test`, need `cortex:admin` when people have to sign in.

## See also

- [README.md](../README.md): what Cortex is and how to start
- [mcp/TOOLS.md](mcp/TOOLS.md): the MCP actions
- [mcp/TRANSPORT.md](mcp/TRANSPORT.md): how AI apps connect
- [CONFIG.md](CONFIG.md): all settings
