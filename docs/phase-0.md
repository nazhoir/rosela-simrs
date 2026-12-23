# Phase 0: foundations

Phase 0 has no clinical features. Its exit criteria: secure login, audit recorded, one-command
installation.

## Done

| Part | Contents |
| --- | --- |
| Monorepo | Cargo workspace (13 crates), Bun workspaces, Turborepo, `just` |
| API | Axum, `/api/v1`, uniform errors `{"error": {"code", "message", "params"}}`, request id, body size limit, strict CORS |
| Contract | OpenAPI 3.1 from utoipa (`openapi/openapi.json`), `@rosela/api-client` from openapi-typescript + openapi-fetch |
| Database | PostgreSQL, one schema per module (`core`, `iam`, `audit`, `terminology`, `telemetry`), UUIDv7, SQLx with compile-time checked queries (`.sqlx/`) |
| Login | Argon2id, 12-character password policy, sessions in Redis (hashed tokens), HttpOnly `__Host-` cookie + CSRF token, bearer tokens for native clients, rate limits per account and IP |
| MFA | TOTP with a QR code, 10 single-use recovery codes, secrets encrypted with AES-256-GCM using a key kept outside the database |
| Permissions | Roles per facility, `module.resource.action` permissions, checked in every use case |
| Audit | Append-only `audit.event` (triggers reject UPDATE/DELETE/TRUNCATE on every partition), SHA-256 hash chain, monthly partitions, `roselactl audit-verify` |
| Database roles | Per-module roles; the API and worker run as a runtime role without DDL rights and with insert-only access to the audit log; row level security on facility-owned tables as a second guard on `facility_id` |
| Multi-facility | `facility_id` on all data, facility picker in the web header, permissions per facility |
| Master data | Units, employees, tariffs (`numeric(18,2)`), ICD-10 search with CSV import |
| Registry | `rosela-telemetry`, four options off by default, JSON preview, `ROSELA_TELEMETRY=off` switch, wizard step and Settings menu |
| Web | Setup wizard, login + MFA, home, units, employees, tariffs, ICD-10, audit log, registry, account security, light/dark theme |
| Kiosk | Self-service kiosk (APM) page and queue display (placeholders), full-screen Tauri shell |
| Desktop | Tauri 2 shell that loads the static web build, `print_receipt` command (no printer driver yet) |
| Mobile | Expo + Expo Router: login (including MFA), token in `expo-secure-store`, facility home |
| Infra | Docker Compose (PostgreSQL 17, Valkey, migrate, api, worker, web, Caddy), distroless Dockerfiles |
| CI | fmt, clippy, tests with PostgreSQL and Redis, OpenAPI and `.sqlx` checks, cargo-deny, licence and SPDX checks, layer rules, i18n, DCO, gitleaks, web/kiosk builds, Expo bundle, Tauri check |

## Not done yet (rest of phase 0 and later)

- Passkeys/WebAuthn as the main second factor; TOTP already exists as a fallback.
- 15-minute access tokens + rotated refresh tokens for desktop and mobile. Native clients currently
  use a session token with the same lifetime as the cookie.
- Progressive lockout, new-device login notifications, a revocable device list.
- `Idempotency-Key` header, SSE, outbox.
- User and role management from the UI (today: the first admin comes from the wizard).
- OIDC login (SSO) and kiosk device accounts.
- pgBackRest/WAL-G backups in Compose and `roselactl upgrade`.
- Playwright end-to-end tests.
- Registry submissions (phase 1) and the `apps/registry` service.
