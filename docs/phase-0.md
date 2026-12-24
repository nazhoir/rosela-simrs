# Phase 0: foundations

Phase 0 has no clinical features. Its exit criteria: secure login, audit recorded, one-command
installation.

## Done

| Part | Contents |
| --- | --- |
| Monorepo | Cargo workspace (13 crates), Bun workspaces, Turborepo, `just` |
| API | Axum, `/api/v1`, uniform errors `{"error": {"code", "message", "params"}}`, request id, body size limit, strict CORS |
| Contract | OpenAPI 3.1 from utoipa (`openapi/openapi.json`), `@rosela/api-client` from openapi-typescript + openapi-fetch |
| Database | PostgreSQL, one schema per module (`core`, `iam`, `audit`, `terminology`, `telemetry`, `integration`), UUIDv7, SQLx with compile-time checked queries (`.sqlx/`) |
| Login | Argon2id, 12-character password policy, sessions in Redis (hashed tokens), HttpOnly `__Host-` cookie + CSRF token, 15-minute access tokens with rotating refresh tokens (reuse detection) for native clients, progressive account lockout, limit per IP |
| Devices | List of signed-in devices with sign-out per device or all others, notices for sign-ins from a new device, a copied refresh token or a locked account |
| MFA | Passkeys (WebAuthn) as the main second factor, TOTP with a QR code as a fallback, 10 single-use recovery codes, TOTP secrets encrypted with AES-256-GCM using a key kept outside the database |
| Permissions | Roles per facility, `module.resource.action` permissions, checked in every use case |
| Single sign-on | OpenID Connect (authorization code with PKCE, ID token checked for signature, issuer, audience, expiry and nonce); a user links the provider account while signed in, sign-in then finds the account by issuer and subject (never by e-mail, never creating accounts); the account's own second factor is still asked |
| Devices | Kiosk (APM) and queue display devices added by an admin, paired once with a 15-minute code, signed in with their own token that reaches only device endpoints; revoke and re-pair from the Perangkat page |
| Users and roles | Admins create accounts with a temporary password that must be changed at first sign-in, change roles per facility, reset passwords and deactivate accounts (sessions end at once); facilities make their own roles; nobody can grant a permission they do not hold; users change their own password |
| Audit | Append-only `audit.event` (triggers reject UPDATE/DELETE/TRUNCATE on every partition), SHA-256 hash chain, monthly partitions, `roselactl audit-verify` |
| Database roles | Per-module roles; the API and worker run as a runtime role without DDL rights and with insert-only access to the audit log; row level security on facility-owned tables as a second guard on `facility_id` |
| Retries and events | `Idempotency-Key` on unsafe requests (added by `@rosela/api-client`), transactional outbox with backoff and `roselactl outbox`, live events over SSE (`GET /api/v1/events`) |
| Multi-facility | `facility_id` on all data, facility picker in the web header, permissions per facility |
| Master data | Units, employees, tariffs (`numeric(18,2)`), ICD-10 search with CSV import |
| Registry | `rosela-telemetry`, four options off by default, JSON preview, `ROSELA_TELEMETRY=off` switch, wizard step and Settings menu |
| Web | Shell of the approved design (side menu grouped Pelayanan, Penunjang, Administrasi; Plus Jakarta Sans headings, Inter text), setup wizard, login + MFA, home, units, employees, tariffs, ICD-10, users, roles, audit log, registry, account security, light/dark theme |
| Kiosk | Self-service kiosk (APM) page and queue display (placeholders), full-screen Tauri shell |
| Desktop | Tauri 2 shell that loads the static web build, `print_receipt` command (no printer driver yet) |
| Mobile | Expo + Expo Router: login (including MFA), token in `expo-secure-store`, facility home |
| Infra | Docker Compose (PostgreSQL 17, Valkey, migrate, api, worker, web, Caddy), distroless Dockerfiles |
| Backups and upgrades | pgBackRest in the PostgreSQL image: continuous WAL archiving, weekly full and daily differential backups, AES-256 encryption, a second disk or S3-compatible storage, point-in-time restore (`infra/restore.sh`); `roselactl upgrade` and `infra/upgrade.sh` (backup first, checks, migrations recorded in the audit log); CI builds the image and restores to a point in time |
| End-to-end | Playwright in Chromium against the real API, PostgreSQL and Redis: setup wizard, sign-in and a wrong password, the grouped menu, adding a unit, a new user replacing the temporary password, and a session ended from another device returning to sign-in (`just e2e`, CI job `e2e`) |
| CI | fmt, clippy, tests with PostgreSQL and Redis, OpenAPI and `.sqlx` checks, cargo-deny, licence and SPDX checks, layer rules, i18n, DCO, gitleaks, web/kiosk builds, Expo bundle, Tauri check |

## Not done yet (phase 1 and later)

- Registry submissions and the `apps/registry` service: done in phase 1.
