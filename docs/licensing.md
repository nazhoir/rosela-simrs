# Lisensi

| Bagian | Lisensi | Alasan |
| --- | --- | --- |
| `apps/*` | AGPL-3.0-or-later | Siapa pun yang mengubah dan menjalankannya sebagai layanan wajib membuka perubahannya |
| Crate inti (`api`, `app`, `domain`, `db`, `auth`, `audit`, `worker`, `terminology`, `telemetry`, `migrate-khanza`, `cli`) | AGPL-3.0-or-later | Logika klinis, keamanan dan alat migrasi tetap terbuka |
| `packages/ui`, `forms`, `i18n`, `tokens`, `config` | AGPL-3.0-or-later | Bagian dari tampilan aplikasi |
| `crates/integrations` | Apache-2.0 | Integrasi SATUSEHAT/BPJS berguna bagi semua SIMRS |
| `crates/payments-core` dan adaptor `payments-*` | Apache-2.0 | Bank dan penyedia pembayaran mudah menambah adaptor |
| `packages/api-client` | Apache-2.0 | Pihak lain boleh membangun aplikasi yang memanggil API Rosela |
| `docs/` | AGPL-3.0-or-later | Bisa dipisah ke CC BY 4.0 nanti |

Penerapan:

- `LICENSE` di root berisi AGPL-3.0; folder Apache-2.0 punya `LICENSE` sendiri.
- Setiap `Cargo.toml` dan `package.json` mengisi `license` dengan kode SPDX, dan setiap file sumber
  diberi header `SPDX-License-Identifier`.
- Paket Apache-2.0 tidak boleh bergantung pada paket AGPL. `scripts/check-licenses.ts` memeriksa
  graf dependensi Rust dan TypeScript di CI. `cargo deny` memeriksa lisensi pihak ketiga.
- Data terminologi (ICD, LOINC, KFA) punya ketentuan pemakaian dari penerbitnya; berkasnya tidak
  ada di repo. Lihat [terminology-data.md](terminology-data.md).
- Kontribusi memakai DCO, tanpa CLA. Karena itu kode kontributor tidak bisa dilisensikan ulang tanpa
  izin masing-masing kontributor. Layanan managed tetap boleh dijual karena AGPL mengizinkannya.
