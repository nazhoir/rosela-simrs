# Fase 0: fondasi

Fase 0 tidak berisi fitur klinis. Gerbangnya: login aman, audit tercatat, instalasi satu perintah.

## Sudah ada

| Bagian | Isi |
| --- | --- |
| Monorepo | Cargo workspace (13 crate), Bun workspaces, Turborepo, `just` |
| API | Axum, `/api/v1`, galat seragam `{"error": {"code", "message", "params"}}`, request id, batas ukuran body, CORS ketat |
| Kontrak | OpenAPI 3.1 dari utoipa (`openapi/openapi.json`), klien `@rosela/api-client` dari openapi-typescript + openapi-fetch |
| Database | PostgreSQL, schema per modul (`core`, `iam`, `audit`, `terminology`, `telemetry`), UUIDv7, SQLx dengan query dicek saat kompilasi (`.sqlx/`) |
| Login | Argon2id, kebijakan kata sandi 12 karakter, sesi di Redis (token di-hash), cookie `__Host-` HttpOnly + token CSRF, token bearer untuk klien native, batas percobaan per akun dan IP |
| MFA | TOTP dengan kode QR, 10 kode pemulihan sekali pakai, rahasia dienkripsi AES-256-GCM dengan kunci di luar database |
| Izin | Peran per fasyankes, izin `modul.sumber.aksi`, dicek di setiap use case |
| Audit | `audit.event` append-only (trigger menolak UPDATE/DELETE/TRUNCATE), rantai hash SHA-256, `roselactl audit-verify` |
| Multi-fasyankes | `facility_id` di semua data, pemilih fasyankes di header web, izin per fasyankes |
| Master | Unit, pegawai, tarif (`numeric(18,2)`), pencarian ICD-10 dengan impor CSV |
| Registri | `rosela-telemetry`, empat pilihan mati secara bawaan, pratinjau JSON, saklar `ROSELA_TELEMETRY=off`, langkah wizard dan menu Pengaturan |
| Web | Wizard pemasangan, login + MFA, beranda, unit, pegawai, tarif, ICD-10, log audit, registri, keamanan akun, tema terang/gelap |
| Kiosk | Halaman APM dan layar panggil (placeholder), shell Tauri layar penuh |
| Desktop | Shell Tauri 2 yang memuat build statis web, perintah `print_receipt` (belum ada driver printer) |
| Mobile | Expo + Expo Router: login (termasuk MFA), token di `expo-secure-store`, beranda fasyankes |
| Infra | Docker Compose (PostgreSQL 17, Valkey, migrate, api, worker, web, Caddy), Dockerfile distroless |
| CI | fmt, clippy, tes dengan PostgreSQL dan Redis, cek OpenAPI dan `.sqlx`, cargo-deny, cek lisensi dan SPDX, aturan lapisan, i18n, DCO, gitleaks, build web/kiosk, bundle Expo, cek Tauri |

## Belum ada (sisa fase 0 dan sesudahnya)

- Passkey/WebAuthn sebagai faktor kedua utama; TOTP sudah ada sebagai cadangan.
- Token akses 15 menit + refresh token yang dirotasi untuk desktop dan mobile. Sekarang klien native
  memakai token sesi yang sama masa berlakunya dengan cookie.
- Penguncian bertahap, notifikasi login dari perangkat baru, daftar perangkat yang bisa dicabut.
- Row Level Security sebagai pagar kedua `facility_id`, dan role database terpisah per modul.
- Partisi bulanan `audit.event`.
- Header `Idempotency-Key`, SSE, outbox.
- Manajemen pengguna dan peran dari UI (sekarang: admin pertama dari wizard).
- Login OIDC (SSO) dan akun perangkat kiosk.
- Backup pgBackRest/WAL-G di Compose dan `roselactl upgrade`.
- Tes end-to-end Playwright.
- Pengiriman registri (fase 1) dan layanan `apps/registry`.
