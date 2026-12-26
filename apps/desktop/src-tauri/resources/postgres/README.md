# Bundled PostgreSQL

The single-PC mode runs PostgreSQL from this folder. The binaries are not
in the repository: `bun run fetch-postgres` (in `apps/desktop`) downloads
the build for this computer, or for `--target <triple>`, and puts `bin/`,
`lib/` and `share/` here before `tauri build`. See `docs/single-pc.md`.
