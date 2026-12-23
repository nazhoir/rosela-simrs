# ADR 0001: Monorepo dengan Cargo, Bun dan Turborepo

Status: diterima (23 Des 2026)

Satu repo berisi Cargo workspace untuk Rust dan Bun workspaces untuk frontend. Turborepo hanya
menjalankan tugas yang terkena perubahan dan menyimpan cache. Alasan: perubahan kontrak API, tipe
TypeScript dan UI masuk dalam satu pull request; untuk tim kecil ini lebih cepat dari polyrepo.
