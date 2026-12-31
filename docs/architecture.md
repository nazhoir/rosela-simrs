# Architecture

A summary of the project's architecture design. Binding decisions are recorded in [adr/](adr/).

## Overview

Four clients call one API. Only the API touches PostgreSQL.

```
web (SvelteKit) ─┐
desktop (Tauri) ─┤                    ┌─ PostgreSQL (source of truth)
kiosk (SvelteKit)┼─► Caddy ─► rosela-api ─┤
mobile (Expo) ───┘                    └─ Redis/Valkey (sessions, rate limits, job queue, live events)
                                  rosela-api worker ─► SATUSEHAT, BPJS (through the outbox)
```

## Backend layers

| Layer | Crate | Contents | Must not |
| --- | --- | --- | --- |
| HTTP | `rosela-api` | Routes, extractors, middleware, errors to JSON | Hold business rules or SQL |
| Use case | `rosela-app` | One function per action, permission checks, transactions, audit | Know about HTTP |
| Domain | `rosela-domain` | Entities, value objects (NIK, codes) | Depend on the database or the network |
| Data | `rosela-db` | SQLx repositories, migrations | Be called directly from handlers |
| Integration | `rosela-integrations` | SATUSEHAT, BPJS, retries, circuit breaker | Depend on AGPL crates |
| Background | `rosela-worker` | Redis Streams consumers, outbox sender, housekeeping | Write without going through `rosela-app` |

`scripts/check-boundaries.ts` checks these rules in CI.

## Database roles and row level security

The schema owner only runs migrations. The API and worker log in as a runtime role
(`rosela_api` in Compose) that `migrate` creates as a member of `rosela_runtime`. That role can
read and write data but cannot change the schema, and it can only append to `audit.event`.

| Role | Can |
| --- | --- |
| `rosela_core`, `rosela_iam`, `rosela_terminology`, `rosela_telemetry`, `rosela_integration` | Read and write their own schema |
| `rosela_audit_writer` | Append to and read `audit.event`, add partitions through `audit.ensure_partition` |
| `rosela_audit_reader` | Read `audit.event` |
| `rosela_readonly` | Read every schema (reports, checks) |
| `rosela_runtime` | All module roles plus `rosela_audit_writer`: what the API and worker use |

Row level security is a second guard behind the permission checks: rows of `core.unit`,
`core.employee`, `core.tariff`, `telemetry.facility_setting`, `integration.outbox` and `audit.event` are only visible to
a transaction that names their facility (`rosela.facility_id`, set by `App::facility_tx`). Work
that spans facilities (setup, registry counts, audit verification) uses `App::system_tx`, which
sets `rosela.scope = 'system'`. A transaction that sets neither sees no facility rows. Superusers
and the schema owner bypass row level security, which is why the API must not run as either.

Three things keep queries fast under these policies. The policy function `core.in_facility_scope`
has no `SET` clause and no sub-select, so PostgreSQL inlines it instead of calling it for every
row; a test guards that. And a query for a day or a period compares the timestamp itself with
`core.day_start(facility, day)`, because converting each row to a local date cannot use an index.
And connections plan each query for its actual values (`plan_cache_mode`), because the generic
plan of a query with optional filters reads the whole table.

`audit.event` is partitioned by month (`audit.event_YYYY_MM`). A partition is created before the
first event of a month, and the worker creates next month's partition ahead of time. Every
partition refuses UPDATE, DELETE and TRUNCATE.

## Retries, the outbox and live events

**Idempotency-Key.** A signed-in client may send `Idempotency-Key` (1 to 255 visible ASCII
characters, a UUID in practice) on POST, PUT, PATCH and DELETE. The API keeps the response for 24
hours per user; the same request with the same key gets that response again, marked
`Idempotent-Replayed: true`, without running twice. The same key with a different method, path or
body is refused (`common.idempotency_key_reused`, 422), and so is a repeat while the first request
still runs (`common.idempotency_in_progress`, 409). Server errors are not kept, so the client may
retry them. Sign-in and setup requests are never kept. `@rosela/api-client` adds a key to every
other unsafe request and repeats it once when the connection drops.

**Outbox.** A use case that has to tell another system (SATUSEHAT, BPJS, a bank) inserts a row
into `integration.outbox` in its own transaction (`usecase::outbox::enqueue`). Nothing is sent
for a change that was rolled back, and nothing is lost while the other system is down. The worker
is woken by `LISTEN rosela_outbox`, takes due messages with `FOR UPDATE SKIP LOCKED` (several
workers never take the same one), and hands each to the handler for its kind. A failure is
retried after 30 s, 1 min, 2 min and so on up to 6 hours; after 12 attempts the message is given
up (`dead`). A message held by a worker that crashed becomes due again after 5 minutes, so
handlers must be safe to run twice and pass the message id to the other system as its idempotency
key where it has one. Kinds this version does not know stay pending for a newer worker.
`roselactl outbox` shows counts per kind and status; `--retry-dead` queues given-up messages
again.

**Live events.** `GET /api/v1/events` streams the signed-in user's events as server-sent events
over Redis publish/subscribe: `notification` (a new security notice) and `session.ended` (the
sessions that were ended; a stream whose own session ends sends it and closes). Delivery is best
effort: events published while a client is disconnected are not repeated, so clients reload state
after they reconnect. The web app uses it to show new notices at once and to return to the
sign-in page when the session is ended from another device.

## Clients

Web, desktop and kiosk use SvelteKit 5 and `@rosela/ui`. Desktop loads the static web build
(`ROSELA_BUILD=static`) and learns the API address at run time (`window.__ROSELA_DESKTOP__`); in
the single-PC mode it runs PostgreSQL, the API and the worker itself, with `crates/local-kv` in
place of Redis ([single-pc.md](single-pc.md), [ADR 0007](adr/0007-single-pc-mode.md)). Mobile uses Expo and shares `@rosela/api-client`, `@rosela/forms`,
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

## Single sign-on and devices

Single sign-on uses OpenID Connect with the authorization code flow and PKCE. The browser goes to
`/api/v1/auth/oidc/start`, which keeps the flow's state, nonce and PKCE verifier in Redis for ten
minutes under a random key that is also set as a short-lived cookie, so the callback only works in
the browser that started it and only once. The ID token is checked for signature, issuer,
audience, expiry and nonce. An account is found by the provider's issuer and subject, linked
earlier by the user while signed in (Keamanan akun); e-mail addresses are never used to find or
create accounts. With `ROSELA__OIDC__REQUIRE_LOCAL_MFA` (on by default) the account's own passkey
or code is still asked. The desktop shell signs in with a password, because it runs on another
origin.

Kiosks and queue displays sign in as devices of one facility. An admin adds a device under
Perangkat and gets an eight-character code valid for 15 minutes; the device exchanges it once at
`POST /api/v1/devices/pair` (limited per IP address) for a random device token, sent as
`Authorization: Device <token>`. Only the SHA-256 of the code and the token is stored. A device
token is not a session: it reaches only `/api/v1/devices/*`. Revoking or re-pairing a device ends
its token at once.

## Users and roles

Accounts belong to the installation; roles are granted per facility. System roles
(`system_admin`, `facility_admin`, `staff`) exist in every facility and cannot be changed; a
facility can add its own roles. Rules that hold in every use case:

- Nobody grants, or takes away, a permission they do not hold in that facility, either through a
  user's roles or by changing a role.
- A change to the account itself (display name, password reset, deactivation) needs
  `iam.user.manage` in every facility where the account has a role.
- Admins do not change their own roles, deactivate themselves or reset their own password here;
  they use the account security page.
- A facility always keeps at least one active user who can manage users and roles.
- An account made by an admin, or after a password reset, has no permissions until its
  temporary password is changed. Deactivation and a reset end every session of the account at once.

## Conventions

- Paths, JSON fields and error codes are in English; user-facing text is Indonesian, from `@rosela/i18n`.
- Times are ISO 8601 with a time zone, stored as `timestamptz`.
- Money is `numeric(18,2)`, a decimal string in JSON.
- Primary keys are UUIDv7; human-readable numbers (medical record number and others) are separate columns.
