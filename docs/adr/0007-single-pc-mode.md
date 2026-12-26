# ADR 0007: Single-PC mode in the desktop app

Status: proposed (26 Dec 2026)

A small practice with one computer should only have to install the desktop app. The app therefore
runs the whole installation itself when the user chooses it (see [../single-pc.md](../single-pc.md)):

- **PostgreSQL is bundled**, not replaced. The same migrations, row level security, roles and
  audit chain apply as on a server, so data can later move to a server unchanged. The binaries are
  the relocatable PostgreSQL 17 builds of the zonky embedded-postgres project (Maven Central,
  pinned SHA-256), because they exist for Windows, macOS and Linux and include `pg_trgm`. They are
  fetched at build time, not committed.
- **Redis is replaced** by `crates/local-kv`, a small Redis-compatible (RESP2) store inside the
  app, because neither Redis nor Valkey ships for Windows. It implements only the commands Rosela
  uses, so the API and worker run unchanged; the API test suite passes against it. It keeps data
  in memory only, which loses sessions on restart and nothing else.
- **The API and the worker run inside the app process** (`crates/standalone`), on loopback only;
  PostgreSQL runs as a child process on a free loopback port. Generated passwords protect both
  from other programs on the computer.
- **Backups are cold copies** of the stopped cluster plus the secrets file, because the bundled
  build has no `pg_dump`: daily at start or close, and on request with a short restart.

Rejected: SQLite (a second database dialect for every query), embedding PostgreSQL through
`postgresql_embedded` (it downloads binaries from GitHub at build or run time), and sidecar server
binaries (more processes to keep alive and stop).
