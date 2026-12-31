<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="brand/svg/rosela-logo-horizontal-dark.svg" />
    <img src="brand/svg/rosela-logo-horizontal-light.svg" alt="Rosela-SIMRS" width="360" />
  </picture>
</p>

# Rosela-SIMRS

An open source hospital management information system (SIMRS) for every kind of health facility
(fasyankes) in Indonesia, from clinics to type A hospitals. Self-host it with a single Docker
Compose file, or use it as a managed service.

> Status: **beta**. Phases [0](docs/phase-0.md), [1](docs/phase-1.md), [2](docs/phase-2.md) and
> [3](docs/phase-3.md) are built. SATUSEHAT, BPJS, E-Klaim and the banks have been tested against
> mock servers only, not against the real services.

## Repository layout

```
apps/
  web/        SvelteKit 5 + Tailwind, for staff and admins (adapter-node on Bun)
  desktop/    Tauri 2 wrapping the static web build (receipt printers, scanners, single-PC mode)
  mobile/     Expo (React Native) + Expo Router, for doctors and nurses
  kiosk/      full-screen SvelteKit: self-service kiosk (APM) and queue display, plus a Tauri shell
  patient/    patient portal (phase 3)
  registry/   the project's own registry service (phase 1)
crates/
  api/            Axum: routes, middleware, OpenAPI (rosela-api binary: serve, worker, migrate)
  app/            use cases: permissions, transactions, audit
  domain/         entities and rules, no I/O
  db/             SQLx repositories and migrations
  clinical-forms/ screenings and other clinical forms as data, with their scoring
  auth/           Argon2id, TOTP, session tokens, column encryption, per-facility authorization
  audit/          audit log with a hash chain
  worker/         background jobs on Redis Streams
  terminology/    ICD-10 (later ICD-9-CM, LOINC, KFA)
  telemetry/      opt-in registry and statistics, no patient data
  integrations/   SATUSEHAT and BPJS (Apache-2.0)
  payments-core/  bank payment, VA and QRIS interfaces (Apache-2.0)
  migrate-khanza/ import from a SIMRS-Khanza database (phase 2)
  cli/            roselactl
  standalone/     single-PC mode: PostgreSQL, API and worker on one computer, for the desktop app
  local-kv/       small Redis-compatible store inside the desktop app (single-PC mode)
packages/
  api-client/  TypeScript client generated from OpenAPI (Apache-2.0)
  ui/          shadcn-svelte components and the forms built from them (docs/ui.md)
  forms/       Zod validation schemas shared by every client
  i18n/        Indonesian text per message code
  tokens/      colours, spacing, typography
  config/      shared tsconfig and ESLint
migrations/    ordered SQL files (sqlx migrate)
openapi/       generated openapi.json (committed)
infra/         Docker Compose, Dockerfiles, Caddy, native/ for servers without Docker
docs/          architecture, ADRs, development, deployment, licensing
brand/         logo, icons, their generator and usage guide (brand/DESIGN.md)
```

## Quick start

Local development is described in [CONTRIBUTING.md](CONTRIBUTING.md#running-the-project). Server
installation is described in [docs/deploy.md](docs/deploy.md) (Docker Compose) and
[docs/deploy-native.md](docs/deploy-native.md) (without Docker). A small practice with one
computer can install only the desktop app, which then runs everything itself: see
[docs/single-pc.md](docs/single-pc.md).

## Principles

- One data gateway: only the API touches PostgreSQL.
- Secure from the start: parameterised queries, server-side sessions, MFA, per-facility
  permissions, an audit log that cannot be altered.
- The contract is the source of truth: OpenAPI is generated from the Rust code, TypeScript types
  from OpenAPI.
- Regulatory compliance: Permenkes 24/2022 on electronic medical records, SATUSEHAT, BPJS, and
  UU 27/2022 (personal data protection).
- Registry and statistics are fully opt-in per facility, with no patient data and no licence key.
- Language: everything users see is in Indonesian (clinical and technical terms may stay in
  English); code, comments, errors, logs, commits, pull requests and docs are in English.

## Licence

Mixed licensing: AGPL-3.0-or-later for the applications, server core and UI; Apache-2.0 for the
SATUSEHAT/BPJS integration clients, the payments library and the API client. Details are in
[docs/licensing.md](docs/licensing.md) and [NOTICE](NOTICE). Contributions use the DCO, with no CLA.
