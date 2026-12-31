# Daily commands. Install just: https://just.systems
set dotenv-load := true

default:
    @just --list

# Start PostgreSQL and Redis in Docker.
services:
    docker compose -f infra/compose.dev.yaml up -d

# Install frontend dependencies.
install:
    bun install

# Apply migrations to the development database.
migrate:
    cargo run -p rosela-api -- migrate

# Drop and recreate the development database.
db-reset:
    sqlx database drop -y && sqlx database create && just migrate

# Run the API and the web app (two terminals are easier: `just api`, `just web`).
dev:
    just api & just web

api:
    cargo run -p rosela-api -- serve

worker:
    cargo run -p rosela-api -- worker

web:
    bun run --cwd apps/web dev

# Regenerate the OpenAPI document and the TypeScript client.
gen-api:
    cargo run -q -p rosela-cli -- openapi --output openapi/openapi.json
    bun run gen:api

# Refresh SQLx offline query data after changing a query.
sqlx-prepare:
    cargo sqlx prepare --workspace

# The Rust tests. The migrations create cluster-wide roles, and the tests
# migrate their databases in parallel, so the roles are created once first.
test:
    ROSELA__DATABASE__URL="${DATABASE_URL:-postgres://rosela:rosela@localhost:5432/rosela}" cargo run -q -p rosela-api -- migrate
    cargo test --workspace

# Everything CI checks, locally.
check:
    cargo fmt --all --check
    cargo clippy --workspace --all-targets -- -D warnings
    just test
    bun run check
    bun run test
    bun run check:licenses
    bun run check:boundaries
    bun scripts/check-i18n.ts

# End-to-end tests in a browser against a fresh database `rosela_e2e`
# (dropped and created again). Needs PostgreSQL, Redis and
# `bunx playwright install chromium` once.
e2e:
    dropdb --if-exists rosela_e2e && createdb rosela_e2e
    ROSELA__DATABASE__URL=postgres://rosela:rosela@localhost:5432/rosela_e2e cargo run -q -p rosela-api -- migrate
    E2E_DATABASE_URL=postgres://rosela:rosela@localhost:5432/rosela_e2e bun run --cwd apps/e2e e2e
