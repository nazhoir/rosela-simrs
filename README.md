<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="brand/svg/rosela-logo-horizontal-gelap.svg" />
    <img src="brand/svg/rosela-logo-horizontal-terang.svg" alt="Rosela-SIMRS" width="360" />
  </picture>
</p>

# Rosela-SIMRS

Sistem informasi manajemen rumah sakit (SIMRS) open source untuk semua jenis fasyankes di
Indonesia, dari klinik sampai RS tipe A. Bisa dipasang sendiri dengan satu Docker Compose, atau
dipakai sebagai layanan managed.

> Status: **fase 0, fondasi**. Belum ada fitur pelayanan pasien. Lihat [docs/phase-0.md](docs/phase-0.md).

## Isi repo

```
apps/
  web/        SvelteKit 5 + Tailwind, untuk petugas dan admin (adapter-node di Bun)
  desktop/    Tauri 2 yang membungkus build statis web (printer struk, scanner)
  mobile/     Expo (React Native) + Expo Router, untuk dokter dan perawat
  kiosk/      SvelteKit layar penuh: APM dan layar panggil, plus shell Tauri
  patient/    portal pasien (fase 3)
  registry/   layanan registri milik proyek (fase 1)
crates/
  api/            Axum: rute, middleware, OpenAPI (biner rosela-api: serve, worker, migrate)
  app/            use case: izin, transaksi, audit
  domain/         entitas dan aturan, tanpa I/O
  db/             repository SQLx dan migrasi
  auth/           Argon2id, TOTP, token sesi, enkripsi kolom, otorisasi per fasyankes
  audit/          log audit dengan rantai hash
  worker/         job latar di Redis Streams
  terminology/    ICD-10 (dan nanti ICD-9-CM, LOINC, KFA)
  telemetry/      registri dan statistik opt-in, tanpa data pasien
  integrations/   SATUSEHAT dan BPJS (Apache-2.0)
  payments-core/  antarmuka pembayaran bank, VA, QRIS (Apache-2.0)
  migrate-khanza/ impor dari database SIMRS-Khanza (fase 2)
  cli/            roselactl
packages/
  api-client/  klien TypeScript hasil generate dari OpenAPI (Apache-2.0)
  ui/          komponen bergaya shadcn-svelte
  forms/       skema validasi Zod untuk semua klien
  i18n/        teks Indonesia per kode pesan
  tokens/      warna, jarak, tipografi
  config/      tsconfig dan ESLint bersama
migrations/    SQL berurutan (sqlx migrate)
openapi/       openapi.json hasil generate (di-commit)
infra/         Docker Compose, Dockerfile, Caddy
docs/          arsitektur, ADR, pengembangan, deploy, lisensi
brand/         logo, ikon, generatornya, dan panduan pemakaian (brand/DESIGN.md)
```

## Mulai cepat

Pengembangan lokal ada di [CONTRIBUTING.md](CONTRIBUTING.md#menjalankan-proyek). Pemasangan di
server ada di [docs/deploy.md](docs/deploy.md).

## Prinsip

- Satu pintu data: hanya API yang menyentuh PostgreSQL.
- Aman sejak awal: query berparameter, sesi di server, MFA, izin per fasyankes, log audit yang
  tidak bisa diubah.
- Kontrak sebagai sumber kebenaran: OpenAPI dihasilkan dari kode Rust, tipe TypeScript dari OpenAPI.
- Patuh regulasi: Permenkes 24/2022 tentang rekam medis elektronik, SATUSEHAT, BPJS, dan UU 27/2022.
- Registri dan statistik sepenuhnya opt-in per fasyankes, tanpa data pasien, tanpa kunci lisensi.

## Lisensi

Lisensi campuran: AGPL-3.0-or-later untuk aplikasi, inti server dan UI; Apache-2.0 untuk klien
integrasi SATUSEHAT/BPJS, pustaka pembayaran, dan klien API. Rincian di [docs/licensing.md](docs/licensing.md)
dan [NOTICE](NOTICE). Kontribusi memakai DCO, tanpa CLA.

Rosela-SIMRS tidak memuat kode SIMRS-Khanza. Khanza hanya dipakai sebagai referensi alur kerja.
