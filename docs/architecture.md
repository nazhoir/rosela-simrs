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

## Clients

Web, desktop and kiosk use SvelteKit 5 and `@rosela/ui`. Desktop loads the static web build
(`ROSELA_BUILD=static`). Mobile uses Expo and shares `@rosela/api-client`, `@rosela/forms`,
`@rosela/i18n` and `@rosela/tokens`. Shared packages are plain TypeScript.

## Authentication

- Browser: HttpOnly session cookie `__Host-rosela_session` (SameSite=Lax, Secure) and an
  `X-CSRF-Token` header on every request that changes data.
- Native: header `X-Rosela-Client: native` at login; the token is sent as `Authorization: Bearer`.
- Sessions are stored in Redis as the SHA-256 of the token; 8 hours idle, 12 hours at most.
- After a successful MFA step the session token is replaced (prevents session fixation).
  Enabling MFA signs out every other session.

## Conventions

- Paths, JSON fields and error codes are in English; user-facing text is Indonesian, from `@rosela/i18n`.
- Times are ISO 8601 with a time zone, stored as `timestamptz`.
- Money is `numeric(18,2)`, a decimal string in JSON.
- Primary keys are UUIDv7; human-readable numbers (medical record number and others) are separate columns.
