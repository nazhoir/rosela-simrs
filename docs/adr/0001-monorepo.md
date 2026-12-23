# ADR 0001: Monorepo with Cargo, Bun and Turborepo

Status: accepted (23 Dec 2026)

One repository holds a Cargo workspace for Rust and Bun workspaces for the frontend. Turborepo only
runs the tasks affected by a change and caches their results. Reason: a change to the API contract,
the TypeScript types and the UI lands in one pull request; for a small team this is faster than a
polyrepo.
