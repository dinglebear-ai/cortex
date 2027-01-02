---
title: "Sign in with Google"
created: 2026-05-08
updated: 2027-01-02
---

# Sign in with Google

Instead of one fixed token for everyone, Cortex can let people sign in with their Google account when they connect an AI app. This uses OAuth 2.0, the standard behind "Sign in with Google" buttons.

`/health` needs no sign-in either way, and both ways follow the same read and admin permissions.

## Set it up at Google

1. Open the [Google Cloud Console](https://console.cloud.google.com) and go to **APIs & Services**, then **Credentials**.
2. Choose **Create Credentials**, **OAuth client ID**, **Web application**.
3. Add this authorized redirect URI: `https://YOUR_PUBLIC_URL/auth/google/callback`.
4. Copy the **Client ID** and the **Client Secret**.

## Set it up in Cortex

### With environment variables

| Variable | Needed | What it is |
|----------|----------|-------------|
| `CORTEX_AUTH_MODE` | yes | Set it to `oauth` |
| `CORTEX_PUBLIC_URL` | yes | The public address, such as `https://cortex.example.com` |
| `CORTEX_GOOGLE_CLIENT_ID` | yes | From Google |
| `CORTEX_GOOGLE_CLIENT_SECRET` | yes | From Google |
| `CORTEX_AUTH_ADMIN_EMAIL` | yes | The Google account that may sign in |
| `CORTEX_AUTH_ALLOWED_REDIRECT_URIS` | no | Addresses an AI app may send people back to after signing in, with commas between them. Needed when that isn't the same machine, for example for Codex |
| `CORTEX_AUTH_DISABLE_STATIC_TOKEN_WITH_OAUTH` | no | `true` unless you change it. Set it to `false` (or `0`, `no`, `n`, `off`) to let `CORTEX_TOKEN` keep working for AI apps next to OAuth. Sending data has its own rules |

### With config.toml

You can set the same things, and a few more, in `config.toml`:

```toml
[mcp.auth]
mode = "oauth"
public_url = "https://cortex.example.com"
google_client_id = "..."         # CORTEX_GOOGLE_CLIENT_ID wins over this
google_client_secret = "..."     # CORTEX_GOOGLE_CLIENT_SECRET wins over this

# The Google account that may sign in
admin_email = "you@example.com"

# Leave this empty. Cortex doesn't use it yet, and won't start with OAuth
# if there is anything in it.
allowed_emails = []

# Files, next to the database
sqlite_path = "auth.db"
key_path = "auth-jwt.pem"

# How long a sign-in lasts
access_token_ttl_secs = 3600    # 1 hour (default)
refresh_token_ttl_secs = 28800  # 8 hours (default)

# Set to false to keep CORTEX_TOKEN working as a way in for emergencies
disable_static_token_with_oauth = true   # default: true
```

## Good to know

- **A sign-in lasts 8 hours.** An app gets a token for 1 hour and renews it on its own until the 8 hours are over. Change that with `[mcp.auth].refresh_token_ttl_secs`.
- **`admin_email` is required.** Cortex doesn't start with OAuth when it is empty. People in the `allowed_users` table of the sign-in database may sign in too.
- **AI apps can introduce themselves.** With OAuth on, Cortex accepts dynamic client registration at `POST /register`, so you don't have to enter each app by hand. An app still can't get in until an allowed person signs in.
- **`CORTEX_TOKEN` no longer works for AI apps** once OAuth is on. To keep it as a way in for emergencies, set `CORTEX_AUTH_DISABLE_STATIC_TOKEN_WITH_OAUTH=false`, or `disable_static_token_with_oauth = false` in `config.toml`.
- **You still need `CORTEX_TOKEN` for OpenTelemetry** (`/v1/logs`, `/v1/metrics` and `/v1/traces`) when other machines can reach Cortex, because those programs can't sign in through a browser. Without it, Cortex doesn't start, unless a gateway in front does the sign-in and you said so. A request can hold 4 MiB of logs, or 8 MiB of metrics or traces.
- **Run it on Linux or another Unix.** Cortex checks that nobody else can read the key files. It can't check that on Windows yet, so there it refuses to start with OAuth.
- **Local stdio needs no sign-in.** `cortex mcp` reads the database directly and ignores these settings.
- **After an update from an old version.** The first start with OAuth puts the old RSA key aside and makes an Ed25519 one. Apps have to renew their sign-in, or people sign in again.
- **Back up `auth-token.key` together with `auth.db`.** It protects the stored sign-ins. Without it, they are of no use.
- **Who owns the files.** In Docker, `auth.db`, `auth-token.key` and `auth-jwt.pem` belong to the container's user. A backup script outside the container may need `sudo`.
- **Renewing gives a new token.** Each time an app renews its sign-in it gets a new refresh token, and the old one stops working shortly after.

## Questions

**How do I take away someone's access?**

If it is the `admin_email` account, put the account that stays in its place and restart. The removed account can't sign in again, unless it is also in the `allowed_users` table.

Then remove it from that table and end its open sign-ins. `refresh_tokens` doesn't hold email addresses, so look up the account's `subject` in `browser_sessions` first. Run this in `auth.db`:

```sql
BEGIN;
DELETE FROM allowed_users WHERE lower(email) = lower('user@example.com');
DELETE FROM refresh_tokens
WHERE subject IN (
  SELECT subject FROM browser_sessions WHERE lower(email) = lower('user@example.com')
);
DELETE FROM browser_sessions WHERE lower(email) = lower('user@example.com');
COMMIT;
```

**How do I replace the signing key?**

Remove the key file and restart. Cortex makes a new one:

```bash
docker compose exec cortex rm /data/auth-jwt.pem   # or your key_path
docker compose restart cortex
```

Every access token stops working at once. Apps renew their sign-in, or people sign in again.

**How do I let someone else in?**

Not through Cortex's settings yet. `[mcp.auth].allowed_emails` has to stay empty. The `allowed_users` table in the sign-in database does count.

**Who can sign in right now?**

The `admin_email` in `config.toml` or `CORTEX_AUTH_ADMIN_EMAIL`, and everyone in this list:

```sql
SELECT email, created_at FROM allowed_users ORDER BY created_at;
```

## How it works inside

For people who build on it. The sign-in code is `lab-auth`, which Cortex shares with Labby.

1. An app calls `/mcp` without a token and gets `401` with `WWW-Authenticate: Bearer resource_metadata="..."`.
2. It reads `/.well-known/oauth-protected-resource`, and from there `/.well-known/oauth-authorization-server`.
3. If Cortex doesn't know the app yet, it registers at `POST /register`.
4. It opens `/authorize` in a browser, with PKCE S256 and `scope=cortex:read`.
5. The person signs in at Google, which sends them back to `/auth/google/callback`.
6. Cortex compares the Google email with `admin_email` and the `allowed_users` table. Then it gives out an access token (1 hour) and a refresh token (8 hours).
7. The app renews with `POST /token?grant_type=refresh_token`, without asking the person again.

These addresses exist when `CORTEX_AUTH_MODE=oauth`:

```text
GET  /.well-known/oauth-authorization-server
GET  /.well-known/oauth-protected-resource
GET  /jwks
POST /register
GET  /authorize
GET  /auth/google/callback
POST /token
```

Every request to `/mcp` passes the same check:

- **Fixed token**: compared in constant time, without the database.
- **Access token**: its EdDSA (Ed25519) signature is checked, without the database.

After that, Cortex checks the permission (`cortex:read` or `cortex:admin`) and runs the action.
