# Architecture

A summary of the project's architecture design. Binding decisions are recorded in [adr/](adr/).

## Overview

Four clients call one API. Only the API touches PostgreSQL.

```
web (SvelteKit) ─┐
desktop (Tauri) ─┤                    ┌─ PostgreSQL (source of truth)
kiosk (SvelteKit)┼─► Caddy ─► rosela-api ─┤
mobile (Expo) ───┘                    └─ Redis/Valkey (sessions, rate limits, job queue)
                                  rosela-api worker ─► SATUSEHAT, BPJS (through an outbox, phase 1+)
```

## Backend layers

| Layer | Crate | Contents | Must not |
| --- | --- | --- | --- |
| HTTP | `rosela-api` | Routes, extractors, middleware, errors to JSON | Hold business rules or SQL |
| Use case | `rosela-app` | One function per action, permission checks, transactions, audit | Know about HTTP |
| Domain | `rosela-domain` | Entities, value objects (NIK, codes) | Depend on the database or the network |
| Data | `rosela-db` | SQLx repositories, migrations | Be called directly from handlers |
| Integration | `rosela-integrations` | SATUSEHAT, BPJS, retries, circuit breaker | Depend on AGPL crates |
| Background | `rosela-worker` | Redis Streams consumers | Write without going through `rosela-app` |

`scripts/check-boundaries.ts` checks these rules in CI.

## Database roles and row level security

The schema owner only runs migrations. The API and worker log in as a runtime role
(`rosela_api` in Compose) that `migrate` creates as a member of `rosela_runtime`. That role can
read and write data but cannot change the schema, and it can only append to `audit.event`.

| Role | Can |
| --- | --- |
| `rosela_core`, `rosela_iam`, `rosela_terminology`, `rosela_telemetry` | Read and write their own schema |
| `rosela_audit_writer` | Append to and read `audit.event`, add partitions through `audit.ensure_partition` |
| `rosela_audit_reader` | Read `audit.event` |
| `rosela_readonly` | Read every schema (reports, checks) |
| `rosela_runtime` | All module roles plus `rosela_audit_writer`: what the API and worker use |

Row level security is a second guard behind the permission checks: rows of `core.unit`,
`core.employee`, `core.tariff`, `telemetry.facility_setting` and `audit.event` are only visible to
a transaction that names their facility (`rosela.facility_id`, set by `App::facility_tx`). Work
that spans facilities (setup, registry counts, audit verification) uses `App::system_tx`, which
sets `rosela.scope = 'system'`. A transaction that sets neither sees no facility rows. Superusers
and the schema owner bypass row level security, which is why the API must not run as either.

`audit.event` is partitioned by month (`audit.event_YYYY_MM`). A partition is created before the
first event of a month, and the worker creates next month's partition ahead of time. Every
partition refuses UPDATE, DELETE and TRUNCATE.

## Clients

Web, desktop and kiosk use SvelteKit 5 and `@rosela/ui`. Desktop loads the static web build
(`ROSELA_BUILD=static`). Mobile uses Expo and shares `@rosela/api-client`, `@rosela/forms`,
`@rosela/i18n` and `@rosela/tokens`. Shared packages are plain TypeScript.

## Authentication

- Browser: HttpOnly session cookie `__Host-rosela_session` (SameSite=Lax, Secure) and an
  `X-CSRF-Token` header on every request that changes data. Idle 8 hours, 12 hours at most.
- Native (mobile, and the web build inside the desktop shell): header `X-Rosela-Client: native` at
  login. The response holds a 15-minute access token, sent as `Authorization: Bearer`, and a refresh
  token. `POST /auth/refresh` returns a new pair and retires the old refresh token; presenting a
  retired refresh token again ends that session and warns the user, because it means the token was
  copied. A native session ends after 14 days without a refresh, 30 days at most. `@rosela/api-client`
  refreshes on its own when given a `tokenStore`.
- Sessions live in Redis. Clients only hold random tokens; Redis stores their SHA-256. Every user can
  see their signed-in devices (`GET /auth/sessions`) and sign out one or all others.
- Second factors: passkeys (WebAuthn, preferred), an authenticator app (TOTP) and ten one-time
  recovery codes. The first second factor a user adds turns two-step verification on and returns
  the recovery codes. The only remaining second factor cannot be removed. Passkeys need
  `passkey.rp_id` (the domain users open) and `passkey.origin`; Compose sets both from
  `ROSELA_DOMAIN`. The mobile app uses TOTP for now.
- After a successful second factor the session is replaced (prevents session fixation). Enabling
  MFA signs out every session.
- Every browser gets a random device ID cookie; native apps keep the device ID the API hands out
  and send it as `X-Rosela-Device`. A sign-in from a device the user has not used before creates a
  security notice for the user and an audit event.
- Failed sign-ins lock the account name (whether or not it exists) progressively: one minute at the
  fifth failure within a day, doubling with each further failure, at most an hour. The owner gets a
  notice the first time. Each IP address is also limited to 50 attempts per 15 minutes.

## Conventions

- Paths, JSON fields and error codes are in English; user-facing text is Indonesian, from `@rosela/i18n`.
- Times are ISO 8601 with a time zone, stored as `timestamptz`.
- Money is `numeric(18,2)`, a decimal string in JSON.
- Primary keys are UUIDv7; human-readable numbers (medical record number and others) are separate columns.
