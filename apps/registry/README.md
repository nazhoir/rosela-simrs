# apps/registry

The project's own registry service (`rosela-registry`, Axum and a small PostgreSQL database). It
receives the opt-in messages of Rosela installations: the daily update check, facility
registrations and monthly statistics in ranges. It is run by the project, never installed at a
hospital. Licence: AGPL-3.0-or-later.

What it keeps, in the `registry` schema:

- `installation`: the random installation id, Rosela version, operating system, first and last day
  seen.
- `facility`: name, kind, regency, province, optional contact email and whether the facility may
  be listed publicly, under a facility reference that cannot be turned back into the facility's
  id.
- `monthly_stats`: per facility per month, the modules in use and ranges of active users, visits
  and beds.

It stores no IP address and no exact times. A facility that turns registration off is deleted with
its statistics on the next message, and an installation silent for 12 months is deleted with
everything it sent. Payloads with unknown fields or another schema version are refused.

## Dashboard

`/` shows how Rosela is used, from `/v1/summary`: active installations, versions, facility kinds,
provinces, modules in use and monthly visit ranges. It shows counts only, never a facility's name,
and folds every group of fewer than three into "other" (left out while that is under three too), so
no single facility can be picked out. The page loads only its own script and style.

## Running it

```sh
REGISTRY_DATABASE_URL=postgres://registry@localhost/registry \
REGISTRY_BIND=127.0.0.1:8090 \
REGISTRY_LATEST_VERSION=0.2.0 \
REGISTRY_RELEASE_URL=https://github.com/nazhoir/rosela-simrs/releases/tag/v0.2.0 \
REGISTRY_SECURITY_RELEASE=false \
cargo run -p rosela-registry
```

Put it behind a TLS proxy that does not log client addresses. Installations send to it once their
`ROSELA_REGISTRY_URL` points at it.

| Method | Path | What |
| --- | --- | --- |
| POST | `/v1/update-check` | Records the version and answers with the newest release |
| POST | `/v1/facilities` | Registers or updates a facility |
| POST | `/v1/facilities/withdraw` | Deletes a facility and its statistics |
| POST | `/v1/stats` | Monthly statistics of a facility |
| GET | `/v1/public-facilities` | Facilities that allowed a public listing (name, kind, place) |
| GET | `/v1/summary` | Counts for the dashboard: installations, versions, facility kinds, provinces, modules, monthly visit ranges |
| GET | `/` | The dashboard page, which draws `/v1/summary` |
| GET | `/health` | `ok` |
