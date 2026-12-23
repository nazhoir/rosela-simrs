# Contributing to Rosela-SIMRS

Thank you for helping build Rosela-SIMRS. This document explains how to run the project, the
code rules, the licence of each folder, and how to sign off your contributions with the DCO.

## Developer Certificate of Origin (DCO)

Rosela-SIMRS uses the DCO, with no CLA. You do not need to sign any agreement. Add a
`Signed-off-by` line to every commit, as a statement that you have the right to contribute that
code under the licence of the folder it is in.

```sh
git commit -s -m "Add unit code validation"
```

The line Git adds:

```
Signed-off-by: Your Name <you@example.com>
```

The name and email must match the commit author (`git config user.name` and
`git config user.email`). CI rejects pull requests that contain commits without a sign-off. To
fix older commits: `git rebase --signoff main`, then push again.

By adding a sign-off, you certify the following DCO 1.1 text:

```
Developer's Certificate of Origin 1.1

By making a contribution to this project, I certify that:

(a) The contribution was created in whole or in part by me and I
    have the right to submit it under the open source license
    indicated in the file; or

(b) The contribution is based upon previous work that, to the best
    of my knowledge, is covered under an appropriate open source
    license and I have the right under that license to submit that
    work with modifications, whether created in whole or in part
    by me, under the same open source license (unless I am
    permitted to submit under a different license), as indicated
    in the file; or

(c) The contribution was provided directly to me by some other
    person who certified (a), (b) or (c) and I have not modified
    it.

(d) I understand and agree that this project and the contribution
    are public and that a record of the contribution (including all
    personal information I submit with it, including my sign-off) is
    maintained indefinitely and may be redistributed consistent with
    this project or the open source license(s) involved.
```

## Licence of each folder

| Folder | Licence |
| --- | --- |
| `apps/*`, the core crates in `crates/*`, `packages/ui`, `forms`, `i18n`, `tokens`, `config`, `docs/` | AGPL-3.0-or-later |
| `crates/integrations`, `crates/payments-core` (and future `payments-*` adapters), `packages/api-client` | Apache-2.0 |

The rules:

- Every source file starts with the `SPDX-License-Identifier` that matches its folder.
- Apache-2.0 packages must not depend on AGPL packages. `bun run check:licenses` checks this.

## Running the project

Requirements: stable Rust, Bun 1.4 or newer, Docker (for PostgreSQL and Redis), and
[just](https://just.systems). The desktop and kiosk apps need the Tauri 2 prerequisites for your
operating system.

```sh
cp .env.example .env              # set ROSELA__SECURITY__DATA_KEY with: cargo run -p rosela-cli -- gen-key
just services                     # PostgreSQL 17 + Valkey in Docker
just install                      # bun install
just migrate
just api                          # API at http://localhost:8080
just web                          # web at http://localhost:5173
```

Open http://localhost:5173. The setup wizard asks for a token; in development it is
`dev-setup-token` from `.env`.

Other apps:

- Kiosk: `bun run --cwd apps/kiosk dev` (http://localhost:5174)
- Desktop: `bun run --cwd apps/desktop dev`
- Mobile: `bun run --cwd apps/mobile start`, then open it in Expo Go or a development build. Set
  `EXPO_PUBLIC_ROSELA_API_URL` to an API address the phone can reach.

## Code rules

- Language: code, file and folder names, table names, JSON keys, API paths, environment
  variables, comments, error and log messages, commit messages, pull requests and docs are in
  English.
- All text that users read is in Indonesian; clinical, technical and medical terms that are
  usually written in English may stay in English. The API sends error codes
  (`auth.invalid_credentials`); their text lives in `packages/i18n`. `scripts/check-i18n.ts` fails
  when a code has no text.
- Backend layers: `api` (HTTP) calls `app` (use cases), `app` calls `db`. Handlers do not touch
  the database. `domain` depends on nothing. `scripts/check-boundaries.ts` checks this.
- Every use case that changes data writes the audit log in the same transaction.
- Money is always `numeric(18,2)` in the database and a decimal string in JSON, never a float.
- After changing SQL queries: `just sqlx-prepare`. After changing the API contract: `just gen-api`.
  Both are committed; CI fails when they are out of date.
- Shared packages (`api-client`, `forms`, `i18n`, `tokens`) are plain TypeScript, with no Svelte,
  React or browser APIs, so the Expo app can use them.

Run `just check` before opening a pull request.

## Test data

Never use real patient data in code, tests, issues or screenshots.
