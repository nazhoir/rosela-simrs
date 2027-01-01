# Single-PC mode (desktop app only)

For a small practice with one computer, such as an independent doctor's practice or a small
clinic, the desktop app can run the whole installation by itself: PostgreSQL, the API and the
worker, on that computer, without Docker, a server or manual set-up. Installing the desktop app
(Windows, Linux or macOS) is all it takes.

## First start

On first start the app asks how this computer runs Rosela:

- **Satu komputer ini saja** (single-PC mode): the app creates the database in the user's profile,
  starts it, applies the migrations and opens the first-run wizard. The wizard's setup token is
  filled in by the app.
- **Sambungkan ke server rumah sakit**: the app is a counter client of an existing server (Docker
  or native installation), as before. The server address (`https://...`) is entered here.

The choice is kept on the computer (`mode.json` in the app's configuration folder) and can be
changed later under **Data dan cadangan** (single-PC mode) or on the start screen. Changing the
mode does not delete the single-PC data.

## What runs

| Part          | Single-PC mode                                                                 |
| ------------- | ------------------------------------------------------------------------------ |
| PostgreSQL 17 | Bundled with the app, started with `pg_ctl` on a free port of `127.0.0.1`.     |
| Redis/Valkey  | Not needed: `crates/local-kv`, a small Redis-compatible store inside the app.  |
| API, worker   | Inside the app process (`crates/standalone`), the API on `127.0.0.1:47800`.    |
| Web app       | The app's own web view, signed in as a native client (bearer tokens).          |

Nothing listens on the network: other computers, phones, kiosks and queue displays cannot connect.
When a practice grows to several computers, install a server ([deploy.md](deploy.md) or
[deploy-native.md](deploy-native.md)), move the data there and switch the app to
**Sambungkan ke server rumah sakit**.

PostgreSQL and the store are protected even from other programs on the computer: PostgreSQL uses
generated passwords (SCRAM), the store requires a generated password on every connection, and the
data folder can only be read by the user. The store keeps its data in memory only: after a restart
users sign in again. Everything that must be kept is in PostgreSQL.

Integrations (SATUSEHAT, BPJS, bank payments) work as on a server and need internet when used.

## Where the data is

`server/` in the app's local data folder:

| System  | Folder                                                            |
| ------- | ----------------------------------------------------------------- |
| Windows | `%LOCALAPPDATA%\id.rosela.simrs.desktop\server`                   |
| macOS   | `~/Library/Application Support/id.rosela.simrs.desktop/server`    |
| Linux   | `~/.local/share/id.rosela.simrs.desktop/server`                   |

It holds `postgres/` (the database cluster), `secrets.json` (database passwords, the data key that
encrypts secrets stored in the database, the setup token), `settings.json` (backup choices),
`backups/` and `logs/` (`desktop.log`, `postgresql.log`).

## Backups

The bundled PostgreSQL has no `pg_dump`, so a backup is a copy of the stopped database folder
together with `secrets.json`, in one `rosela-backup-<UTC time>.tar.gz`. A copy of a stopped
cluster is always consistent.

- **Daily**: when the app starts or closes and the newest backup is older than 20 hours.
- **Now**: **Cadangkan sekarang** under **Data dan cadangan** (admins). PostgreSQL stops for a few
  seconds and starts again on the same port; requests in between fail and can be repeated.
- **Kept**: the newest 14 by default; the number and the folder can be changed. Choose a USB disk
  or a folder synced to the cloud so a broken computer does not take the backups with it.
- **Restore**: **Pulihkan** next to a backup. The app stops the server, replaces `postgres/` and
  `secrets.json` with the backup's (the replaced ones stay next to them as `*.before-restore`
  until the next restore), and starts again.

A backup holds patient data and the data key: keep it as carefully as the computer itself.

Without the app, `rosela-standalone` does the same from a terminal (see below):
`rosela-standalone backup|backups|restore`.

## Updates

A new version of the app applies its migrations at start, after the same checks as
`roselactl upgrade`: it refuses a database that a newer release migrated, and refuses to migrate
when the audit log chain is broken.

An admin updates under **Pembaruan sistem**, which backs up first and can go back to the version
before: see [updates.md](updates.md#the-desktop-app). Installing a newer installer over the app works
too; then make a backup yourself first.

## Building the app

The PostgreSQL binaries are not in the repository. Before `tauri build`:

```sh
cd apps/desktop
bun run fetch-postgres                         # for this computer
bun run fetch-postgres --target aarch64-apple-darwin
```

The script downloads the relocatable PostgreSQL 17 build of the zonky embedded-postgres project
from Maven Central, checks its SHA-256 against the sums pinned in
`apps/desktop/scripts/fetch-postgres.ts`, and unpacks `bin/`, `lib/` and `share/` into
`apps/desktop/src-tauri/resources/postgres/`, which the bundle carries. It needs `tar` with xz
support (on Windows, Git Bash's `tar`). Targets: `x86_64-unknown-linux-gnu`,
`aarch64-unknown-linux-gnu`, `x86_64-apple-darwin`, `aarch64-apple-darwin`,
`x86_64-pc-windows-msvc`.

The desktop crate compiles the server crates, which check their SQL against the committed
`.sqlx/` data: build with `SQLX_OFFLINE=true`.

For development without a bundle, `ROSELA_POSTGRES_BIN=/path/to/postgres/bin` points the app at
another PostgreSQL 17, and `rosela-standalone` runs the single-PC server without the app:

```sh
cargo run -p rosela-standalone -- run --data-dir /tmp/rosela-one --postgres-bin /path/to/bin \
  --port 8080 --allow-origin http://localhost:5173
```

PostgreSQL refuses to run as root (Linux, macOS) or with administrator rights it cannot drop.

## Limits

- One computer only; no kiosk, queue display or mobile app.
- No point-in-time recovery: a restore brings back the state of the backup.
- Passkeys and single sign-on (OIDC) are off; sign-in is by password and authenticator code.
- Not yet tested on real Windows and macOS installs. On macOS, notarising the app needs the
  bundled PostgreSQL binaries signed too. Windows needs the Microsoft Visual C++ runtime, which
  most computers already have.
