# Server installation

The default shape is Docker Compose on one hospital server. Only Caddy (ports 80/443) is exposed;
the API, PostgreSQL and Redis sit on Docker's internal network. To install without Docker, with
the distribution's packages and systemd, see [deploy-native.md](deploy-native.md).

```sh
cp infra/.env.example infra/.env
# Set POSTGRES_PASSWORD and ROSELA_DB_RUNTIME_PASSWORD (openssl rand -hex 24 each),
# ROSELA_BACKUP_PASSPHRASE (openssl rand -base64 48) and ROSELA_DATA_KEY:
docker run --rm --entrypoint roselactl ghcr.io/nazhoir/rosela-api gen-key
docker compose -f infra/compose.yaml --env-file infra/.env up -d
docker compose -f infra/compose.yaml logs api | grep setup_token
```

Open `https://ROSELA_DOMAIN/setup`, enter the setup token from the log, then create the first
facility and the admin account. After signing in, turn on two-step verification under
**Keamanan akun** (account security).

Until images are published to GHCR, build from source:

```sh
docker compose -f infra/compose.yaml --env-file infra/.env build
```

## Database accounts

`POSTGRES_PASSWORD` belongs to the schema owner, which only the `migrate` service uses. On every
start, `migrate` creates or updates the `rosela_api` login role with `ROSELA_DB_RUNTIME_PASSWORD`;
the API and worker connect as that role, which cannot change the schema or the audit log. To
change the runtime password, change it in `infra/.env` and run `docker compose up -d` again.

## Data key

`ROSELA_DATA_KEY` encrypts secrets in the database (currently TOTP secrets). Keep a copy somewhere
safe outside the server. Without this key, every user's MFA has to be set up again.

## ICD-10 import

```sh
docker compose -f infra/compose.yaml run --rm -v "$PWD/icd10.csv:/icd10.csv:ro" \
  --entrypoint roselactl api import-icd10 --file /icd10.csv --version 2019
```

## Backups

Permenkes 24/2022 asks that medical records are backed up and can be restored. The `postgres`
image includes pgBackRest:

- every change (WAL) is archived as it happens, at the latest every five minutes, so a restore
  can go back to any moment;
- the `backup` service takes a full backup on Sundays and a differential one on the other days at
  `ROSELA_BACKUP_HOUR`, and keeps `ROSELA_BACKUP_KEEP_FULL` full backups (four weeks by default);
- backups are compressed and encrypted with `ROSELA_BACKUP_PASSPHRASE` (AES-256). **Keep the
  passphrase and `ROSELA_DATA_KEY` outside the server**: without them the backups are useless;
- backups go to `ROSELA_BACKUP_DIR` (put it on a second disk or a NAS share) or to S3-compatible
  storage in another building (`ROSELA_BACKUP_S3_*`). A Docker volume on the same disk does not
  survive a broken disk.

```sh
# What is there, and whether the last backups worked
docker compose -f infra/compose.yaml --env-file infra/.env exec backup rosela-pgbackrest info
# A backup now (for example before maintenance)
docker compose -f infra/compose.yaml --env-file infra/.env exec backup rosela-pgbackrest backup --type=full
```

The `backup` service turns unhealthy when the last good backup is older than two days
(`docker compose ps`).

### Restore

```sh
infra/restore.sh                                     # the latest state
infra/restore.sh --target "2026-12-24 09:30:00+07"   # a point in time, for example before a mistake
```

The script asks for confirmation, stops the services, restores over the database, starts
everything again and checks the audit log chain. Then take a new full backup. Practise a restore
on a spare server at least once a quarter, so that you know it works before you need it.

## Upgrades

An admin can update from the app, under **Pembaruan sistem**: see [updates.md](updates.md). By hand:

```sh
# Set ROSELA_VERSION in infra/.env to the new release, then:
infra/upgrade.sh            # or: infra/upgrade.sh --build to build from source
```

`upgrade.sh` pulls the new images, takes a differential backup and stops if that fails, runs
`roselactl upgrade` (which refuses a database that a newer release already migrated and a broken
audit log chain, applies the migrations and records the upgrade in the audit log) and restarts
the services. `roselactl upgrade --dry-run` lists pending migrations without changing anything.
If something goes wrong after the backup, `infra/restore.sh` brings the database back.

Pre-release images such as `v0.4.0-beta.1` never move `latest`; see [Releasing](releasing.md).

An installation that started on the earlier `postgres:17-alpine` image moves to this Debian based
image with `docker compose exec postgres psql -U rosela -c 'REINDEX DATABASE rosela'` after the
first start, because the C library's sorting rules differ.
