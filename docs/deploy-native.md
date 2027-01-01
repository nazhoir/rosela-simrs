# Server installation without Docker

Rosela can also run straight on one Debian 12 or Ubuntu 24.04 server, with the distribution's
PostgreSQL, Redis, pgBackRest and Caddy packages and systemd. The scripts in `infra/native/` set it
up the same way as the Docker Compose installation in [deploy.md](deploy.md): only Caddy (ports 80
and 443) is reachable from the network, the API listens on `127.0.0.1:8080`, the web app on
`127.0.0.1:3000`, and the API and worker log in to PostgreSQL as `rosela_api`, which cannot change
the schema or the audit log.

Choose this when the hospital's IT team already looks after PostgreSQL servers, or when Docker
is not allowed. Docker Compose stays the simpler choice for everyone else.

## What the server needs

- Debian 12 or Ubuntu 24.04, 64-bit, with systemd. Other distributions work if they have the same
  packages and service names, but the scripts are not tested there.
- PostgreSQL 16 or newer. The scripts are tested with 16; Debian 12 ships 15, so add the
  PostgreSQL project's apt repository (apt.postgresql.org) there first.
- For building: Rust (stable, through [rustup](https://rustup.rs)), Bun 1.x, git, a C compiler,
  about 4 GB of RAM and 10 GB of free disk. You can build on another computer with the same
  distribution and copy `dist/rosela/` over.
- A domain name that points at the server. A public name gets a Let's Encrypt certificate; an
  internal name gets one from Caddy's local CA, which you install on the hospital's PCs.

## Installation

```sh
sudo apt install postgresql redis-server pgbackrest caddy openssl git build-essential
git clone https://github.com/nazhoir/rosela-simrs.git && cd rosela-simrs
infra/native/build.sh                              # as your own user, not root
sudo infra/native/install.sh --domain simrs.example.org --backup-dir /mnt/backup/rosela
```

`build.sh` puts the API, `roselactl`, the web app and the Bun binary in `dist/rosela/`.
`install.sh` then:

1. creates the `rosela` system user and copies the release to `/opt/rosela`;
2. writes the settings and secrets to `/etc/rosela/` (each file readable by root only):
   `rosela.env` for the API, worker and `roselactl`, `owner.env` for the schema owner, which only
   migrations use, `backup.env` for pgBackRest and `web.env` for the web app;
3. creates the PostgreSQL role `rosela` (owner of the schema, not a superuser) and the database
   `rosela`;
4. turns on WAL archiving to pgBackRest and restarts PostgreSQL once;
5. turns on Redis's append-only file, so sessions survive a restart;
6. installs the systemd units, starts Rosela and takes the first full backup;
7. writes `/etc/caddy/Caddyfile` (the old one is kept as `Caddyfile.before-rosela`) and restarts
   Caddy.

At the end it prints where the data key, the backup passphrase and the setup token are. **Copy the
data key (`ROSELA__SECURITY__DATA_KEY` in `rosela.env`) and the backup passphrase
(`ROSELA_BACKUP_PASSPHRASE` in `backup.env`) somewhere safe outside the server.** Without the data
key every user's two-step verification has to be set up again; without the passphrase no backup
can be restored.

Open `https://simrs.example.org/setup`, enter the setup token
(`ROSELA__SECURITY__SETUP_TOKEN` in `/etc/rosela/rosela.env`), then create the first facility and
the admin account. After signing in, turn on two-step verification under **Keamanan akun**
(account security).

Running `install.sh` again is safe: it keeps the secrets in `/etc/rosela`, the database and the
backups as they are, and only brings the files and settings back in line.

## Services

| Unit                  | What it runs                                                    |
| --------------------- | --------------------------------------------------------------- |
| `rosela.target`       | All of Rosela: `sudo systemctl restart rosela.target`           |
| `rosela-migrate`      | Migrations as the schema owner, before the API and worker start |
| `rosela-api`          | The HTTP API                                                    |
| `rosela-worker`       | Background jobs and the outbox (messages to SATUSEHAT, BPJS)    |
| `rosela-web`          | The web app                                                     |
| `rosela-backup.timer` | The daily backup at 01:00                                       |

Logs go to the journal: `journalctl -u rosela-api -f`. `systemctl status rosela.target` shows
whether everything runs.

To change a setting (for example single sign-on, `ROSELA__OIDC__*`), edit `/etc/rosela/rosela.env`
and run `sudo systemctl restart rosela.target`. A TOML file at `/etc/rosela/rosela.toml` is read
too, if you prefer one; environment values win over it.

## Database accounts

`owner.env` holds the schema owner's URL, which only `rosela-migrate` and `roselactl` use. Each
time `rosela-migrate` runs it creates or updates the `rosela_api` login role with
`ROSELA__DATABASE__RUNTIME_PASSWORD`. To change that password, change it in `owner.env` and in the
URL in `rosela.env` (both must match), then restart `rosela.target`.

PostgreSQL only needs to accept connections on `127.0.0.1` with a password, which is the default
on Debian and Ubuntu.

## roselactl

`sudo roselactl ...` runs `roselactl` with the settings in `/etc/rosela`, for example:

```sh
sudo roselactl audit-verify
sudo roselactl outbox
sudo cp icd10.csv /var/lib/rosela/ && sudo chown rosela /var/lib/rosela/icd10.csv
sudo roselactl import-icd10 --file /var/lib/rosela/icd10.csv --version 2019
```

`roselactl` runs as the `rosela` user, so a file it reads must be readable by that user.

## Backups

The same rules as in [deploy.md](deploy.md#backups) apply: every change is archived as it
happens (at the latest every five minutes), a full backup runs on Sundays and a differential one
on the other days, four full backups are kept, and everything is encrypted with the backup
passphrase. The repository is the `--backup-dir` you gave to `install.sh`
(`/var/backups/rosela` by default). Put it on a second disk or a NAS share, or set the
`ROSELA_BACKUP_S3_*` values in `/etc/rosela/backup.env` and run `install.sh` again to back up to
S3-compatible storage in another building.

```sh
# What is there, and whether the last backups worked
sudo -u postgres pgbackrest --config=/etc/pgbackrest/pgbackrest.conf --stanza=rosela info
cat /var/lib/pgbackrest/last-success
# A backup now (for example before maintenance)
sudo -u postgres /opt/rosela/bin/rosela-backup full
```

To back up at another time, run `sudo systemctl edit rosela-backup.timer` and add:

```ini
[Timer]
OnCalendar=
OnCalendar=*-*-* 22:00:00
```

`systemctl list-timers rosela-backup.timer` shows when the next backup runs, and
`journalctl -u rosela-backup` shows how the last ones went. Have your monitoring warn when
`/var/lib/pgbackrest/last-success` is older than two days.

### Restore

```sh
sudo rosela-restore                                     # the latest state
sudo rosela-restore --target "2026-12-24 09:30:00+07"   # a point in time, for example before a mistake
```

The script asks for confirmation, stops Caddy, Rosela, the backup timer and PostgreSQL, restores
over the data directory, starts everything again and checks the audit log chain. Then take a new
full backup (`sudo -u postgres /opt/rosela/bin/rosela-backup full`). Practise a restore on a spare
server at least once a quarter.

Restoring onto a different server (for example after the old one broke) is not covered by the
scripts yet: `rosela-restore` expects the server whose backups it restores.

## Upgrades

An admin can update from the app, under **Pembaruan sistem**: see [updates.md](updates.md). By hand:

```sh
cd rosela-simrs
git pull                       # or check out a release tag
infra/native/build.sh
sudo infra/native/upgrade.sh
```

`upgrade.sh` takes a differential backup and stops if that fails, lets the new `roselactl` check
the database and the audit log (`roselactl upgrade --dry-run`), stops Rosela, installs the new
release, runs `roselactl upgrade` (which applies the migrations and records the upgrade in the
audit log) and starts Rosela again. If something goes wrong after the backup, `sudo rosela-restore`
brings the database back.

## Desktop, kiosk and mobile apps

The desktop and kiosk apps (Tauri) and the mobile app (Expo) connect to the server the same way
as with Docker; nothing changes on the server side. Until releases are published they are built
from `apps/desktop`, `apps/kiosk` and `apps/mobile` (see
[CONTRIBUTING.md](../CONTRIBUTING.md#running-the-project)).
