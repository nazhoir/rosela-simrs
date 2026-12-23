# Berkontribusi ke Rosela-SIMRS

Terima kasih sudah mau ikut membangun Rosela-SIMRS. Dokumen ini menjelaskan cara menjalankan proyek,
aturan kode, lisensi tiap folder, dan cara menandatangani kontribusi dengan DCO.

## Developer Certificate of Origin (DCO)

Rosela-SIMRS memakai DCO, tanpa CLA. Anda tidak perlu menandatangani perjanjian apa pun. Cukup
tambahkan baris `Signed-off-by` di setiap commit, sebagai pernyataan bahwa Anda berhak
menyumbangkan kode itu dengan lisensi folder tempat kode itu berada.

```sh
git commit -s -m "Tambah validasi kode unit"
```

Baris yang ditambahkan Git:

```
Signed-off-by: Nama Anda <email@anda.example>
```

Nama dan email harus sama dengan identitas penulis commit (`git config user.name` dan
`git config user.email`). CI menolak pull request yang punya commit tanpa sign-off. Untuk
memperbaiki commit lama: `git rebase --signoff main`, lalu push ulang.

Dengan menambahkan sign-off, Anda menyatakan teks DCO 1.1 berikut (teks resmi, berbahasa Inggris):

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

## Lisensi tiap folder

| Folder | Lisensi |
| --- | --- |
| `apps/*`, crate inti di `crates/*`, `packages/ui`, `forms`, `i18n`, `tokens`, `config`, `docs/` | AGPL-3.0-or-later |
| `crates/integrations`, `crates/payments-core` (dan adaptor `payments-*` nanti), `packages/api-client` | Apache-2.0 |

Aturannya:

- Setiap file sumber diawali `SPDX-License-Identifier` yang sesuai foldernya.
- Paket Apache-2.0 tidak boleh bergantung pada paket AGPL. `bun run check:licenses` memeriksanya.
- Jangan pernah menyalin kode, skema SQL, dump `sik.sql` atau template laporan dari SIMRS-Khanza.
  Lisensinya melarang itu. Alur kerjanya boleh dipelajari, kodenya tidak.

## Menjalankan proyek

Kebutuhan: Rust stabil, Bun 1.4 atau lebih baru, Docker (untuk PostgreSQL dan Redis), dan
[just](https://just.systems). Desktop dan kiosk butuh prasyarat Tauri 2 untuk sistem operasi Anda.

```sh
cp .env.example .env              # isi ROSELA__SECURITY__DATA_KEY dengan: cargo run -p rosela-cli -- gen-key
just services                     # PostgreSQL 17 + Valkey di Docker
just install                      # bun install
just migrate
just api                          # API di http://localhost:8080
just web                          # web di http://localhost:5173
```

Buka http://localhost:5173. Wizard pemasangan meminta token; di mode pengembangan nilainya
`dev-setup-token` dari `.env`.

Aplikasi lain:

- Kiosk: `bun run --cwd apps/kiosk dev` (http://localhost:5174)
- Desktop: `bun run --cwd apps/desktop dev`
- Mobile: `bun run --cwd apps/mobile start` lalu buka di Expo Go atau development build. Isi
  `EXPO_PUBLIC_ROSELA_API_URL` dengan alamat API yang bisa dijangkau ponsel.

## Aturan kode

- Kode, nama tabel, kunci JSON, jalur API, variabel lingkungan dan komentar berbahasa Inggris.
- Semua teks yang dibaca pengguna berbahasa Indonesia. API mengirim kode galat
  (`auth.invalid_credentials`); teksnya ada di `packages/i18n`. `scripts/check-i18n.ts` gagal bila
  ada kode tanpa teks.
- Lapisan backend: `api` (HTTP) memanggil `app` (use case), `app` memanggil `db`. Handler tidak
  menyentuh database. `domain` tidak bergantung pada apa pun. `scripts/check-boundaries.ts`
  memeriksanya.
- Setiap use case yang mengubah data menulis log audit dalam transaksi yang sama.
- Uang selalu `numeric(18,2)` di database dan string desimal di JSON, tidak pernah float.
- Setelah mengubah query SQL: `just sqlx-prepare`. Setelah mengubah kontrak API: `just gen-api`.
  Keduanya di-commit; CI gagal bila tertinggal.
- Paket bersama (`api-client`, `forms`, `i18n`, `tokens`) hanya TypeScript murni, tanpa Svelte,
  React atau API browser, supaya bisa dipakai aplikasi Expo.

Sebelum membuka pull request jalankan `just check`.

## Data uji

Jangan pernah memakai data pasien sungguhan di kode, tes, issue atau tangkapan layar.
