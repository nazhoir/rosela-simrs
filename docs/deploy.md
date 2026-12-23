# Server installation

The default shape is Docker Compose on one hospital server. Only Caddy (ports 80/443) is exposed;
the API, PostgreSQL and Redis sit on Docker's internal network.

```sh
cp infra/.env.example infra/.env
# Set POSTGRES_PASSWORD and ROSELA_DB_RUNTIME_PASSWORD (openssl rand -hex 24 each)
# and ROSELA_DATA_KEY:
docker run --rm --entrypoint roselactl ghcr.io/OWNER/rosela-api gen-key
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

## Not available yet

Automatic backups (pgBackRest/WAL-G to another location, as required by Permenkes 24/2022
Article 20) and `roselactl upgrade` arrive before the pilot. Until then, run scheduled `pg_dump`
backups by hand.
