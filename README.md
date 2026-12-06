# imap-mailbox-api

A small server that exposes IMAP mailboxes as a simple REST API, for clients
that cannot speak IMAP themselves, such as AI agents.

It is written in Rust for small hosts: a static binary in a `scratch` image,
using about 2 MB of memory while idle.

- List folders, count messages, list messages, read a message, mark it as
  read, flag it and move it to another folder
- **It cannot delete mail.** The worst it can do is move a message to the
  wrong folder (the trash included)
- Listing and reading use `BODY.PEEK`, so reading a message does not mark it
  as read
- One process serves several accounts
- Each request logs in to IMAP and logs out when it is done; no connection
  is kept open between requests

## API

Every route except `/healthz` requires `Authorization: Bearer <API_KEY>`.
When `folder` is omitted, `DEFAULT_FOLDER` (`INBOX` by default) is used.
Folder names are UTF-8: pass back the `name` that `folders` returns.

| Method | Path | Description |
| --- | --- | --- |
| `GET` | `/healthz` | Liveness check (does not touch IMAP) |
| `GET` | `/accounts` | Names of the configured accounts |
| `GET` | `/accounts/{account}/folders` | Folder list. `special_use` is the role the server reports (`trash`, `sent`, `junk`, ...) |
| `GET` | `/accounts/{account}/counts?folders=A,B` | Total and unread counts per folder; all folders when `folders` is omitted |
| `GET` | `/accounts/{account}/messages?folder=&limit=20&before_uid=&flagged_only=false` | Newest first. `before_uid` pages back to older messages |
| `GET` | `/accounts/{account}/messages/since?folder=&since_uid=&limit=20&flagged_only=false` | Messages after `since_uid`, oldest first. Pass the highest UID of one call as the next `since_uid` to follow new mail without gaps |
| `GET` | `/accounts/{account}/messages/{uid}?folder=&html=false` | One message: text body, recipients and attachment details. `html=true` adds the HTML body |
| `POST` | `/accounts/{account}/messages/{uid}/seen?folder=` | Mark as read |
| `POST` | `/accounts/{account}/messages/{uid}/flagged?folder=` | Body `{"flagged": true}` sets the flag, `false` clears it |
| `POST` | `/accounts/{account}/messages/{uid}/move?folder=` | Body `{"to": "INBOX.Archive"}` moves the message there |

- `limit` ranges from 1 to 100 (default 20)
- Listings include `uid_validity`. When it changes, earlier UIDs are no
  longer valid
- Errors come back as `{"error": "..."}` with these statuses:
  - 400: bad parameters
  - 401: missing or wrong token
  - 404: unknown account or message
  - 422: message body larger than 8 MiB
  - 502: the IMAP server refused a command, or the connection failed
  - 504: no answer within 60 seconds

```sh
curl -s -H "Authorization: Bearer $API_KEY" \
  'http://127.0.0.1:8642/accounts/main/messages?limit=5'
```

## Configuration (environment variables)

| Variable | Required | Default | Description |
| --- | --- | --- | --- |
| `API_KEY` | yes | - | Bearer token, at least 32 characters |
| `IMAP_HOST` | yes | - | IMAP server (implicit TLS) |
| `IMAP_PORT` | | `993` | |
| `ACCOUNTS` | yes | - | Comma-separated account names (`[a-z0-9]`), used as `{account}` in URLs |
| `IMAP_USER_<NAME>` / `IMAP_PASSWORD_<NAME>` | yes | - | Login for each account; `<NAME>` is the account name in upper case |
| `DEFAULT_FOLDER` | | `INBOX` | |
| `LISTEN_ADDR` | | `127.0.0.1:8642` | The container image sets `0.0.0.0:8642` |
| `IMAP_CA_FILE` | | - | Extra CA certificate (PEM) to trust, for test servers with a private CA |

## Implementation notes

- TLS offers only X25519 and P-256 for the key exchange. Some servers drop
  the connection when the ClientHello carries a post-quantum key share
  (X25519MLKEM768)
- To keep memory low, each account uses at most one IMAP connection at a
  time; other requests for that account wait their turn. Reading a message
  loads all of it into memory, so messages over 8 MiB are refused with 422.
  A single connection also leaves more of the server's per-user connection
  limit to the account's other clients (filters, mail apps)
- Resident memory while idle is about 2 MB (in a `scratch` container)
- `UID SEARCH UID n:*` matches the newest message even when `n` is above
  every UID in the folder, because `*` stands for the highest UID in use.
  `since` filters that message out
- Folder names are converted to and from modified UTF-7 at the IMAP boundary
- Running as PID 1 in a container, the server handles SIGTERM itself
- Logging is one line per request on stderr (method, path, status,
  duration). Tokens and message contents are never logged

## Build and test

```sh
cargo build --release   # the server binary
cargo test              # unit tests
tests/e2e/run.sh        # every route, against a throwaway Dovecot container
# TLS handshake with your own server (no login):
IMAP_HOST=imap.example.com cargo test -- --ignored
```

`tests/e2e/run.sh` uses Docker by default; set `CONTAINER_ENGINE=podman` to
use Podman instead.

## Running

The server needs nothing but the environment variables above, so it runs
just as well directly on a host as in a container.

The [Dockerfile](Dockerfile) builds a static binary and puts it alone on top
of `scratch`:

```sh
docker build -t imap-mailbox-api .
docker run -d --name imap-mailbox-api -p 127.0.0.1:8642:8642 \
  --env-file imap-mailbox-api.env imap-mailbox-api
```

Here `imap-mailbox-api.env` holds the variables listed under Configuration.

[examples/podman-quadlet/](examples/podman-quadlet/imap-mailbox-api.container)
shows one production setup: a rootless Podman container managed by systemd,
with the credentials kept in Podman secrets.

## License

MIT. See [LICENSE](LICENSE).
