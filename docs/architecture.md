# Arsitektur

Ringkasan dari rancangan arsitektur proyek. Keputusan yang mengikat dicatat di [adr/](adr/).

## Gambaran besar

Empat klien memanggil satu API. Hanya API yang menyentuh PostgreSQL.

```
web (SvelteKit) ─┐
desktop (Tauri) ─┤                    ┌─ PostgreSQL (sumber kebenaran)
kiosk (SvelteKit)┼─► Caddy ─► rosela-api ─┤
mobile (Expo) ───┘                    └─ Redis/Valkey (sesi, batas percobaan, antrean job)
                                  rosela-api worker ─► SATUSEHAT, BPJS (lewat outbox, fase 1+)
```

## Lapisan backend

| Lapisan | Crate | Isi | Tidak boleh |
| --- | --- | --- | --- |
| HTTP | `rosela-api` | Rute, ekstraktor, middleware, galat ke JSON | Aturan bisnis atau SQL |
| Use case | `rosela-app` | Satu fungsi per aksi, cek izin, transaksi, audit | Tahu soal HTTP |
| Domain | `rosela-domain` | Entitas, value object (NIK, kode) | Bergantung pada database atau jaringan |
| Data | `rosela-db` | Repository SQLx, migrasi | Dipanggil langsung dari handler |
| Integrasi | `rosela-integrations` | SATUSEHAT, BPJS, retry, circuit breaker | Bergantung pada crate AGPL |
| Latar | `rosela-worker` | Konsumen Redis Streams | Menulis tanpa lewat `rosela-app` |

Aturan ini diperiksa `scripts/check-boundaries.ts` di CI.

## Klien

Web, desktop dan kiosk memakai SvelteKit 5 dan `@rosela/ui`. Desktop memuat build statis web
(`ROSELA_BUILD=static`). Mobile memakai Expo dan berbagi `@rosela/api-client`, `@rosela/forms`,
`@rosela/i18n` dan `@rosela/tokens`. Paket bersama hanya TypeScript murni.

## Autentikasi

- Browser: cookie sesi HttpOnly `__Host-rosela_session` (SameSite=Lax, Secure) dan header
  `X-CSRF-Token` untuk setiap request yang mengubah data.
- Native: header `X-Rosela-Client: native` saat login, token dikirim sebagai `Authorization: Bearer`.
- Sesi disimpan di Redis sebagai SHA-256 dari token; idle 8 jam, maksimum 12 jam.
- Setelah MFA berhasil, token sesi diganti (mencegah session fixation). Mengaktifkan MFA
  mengeluarkan semua sesi lain.

## Konvensi

- Jalur, field JSON, kode galat berbahasa Inggris; teks pengguna berbahasa Indonesia dari `@rosela/i18n`.
- Waktu ISO 8601 dengan zona, disimpan `timestamptz`.
- Uang `numeric(18,2)`, string desimal di JSON.
- Kunci utama UUIDv7; nomor yang dibaca manusia (No. RM dan lainnya) kolom terpisah.
