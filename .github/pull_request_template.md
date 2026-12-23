## Ringkasan

Apa yang berubah dan kenapa.

## Cara menguji

- [ ] `just check` lulus di mesin saya

## Daftar periksa

- [ ] Setiap commit punya `Signed-off-by` (`git commit -s`), lihat CONTRIBUTING.md
- [ ] Tidak ada kode, SQL atau template yang disalin dari SIMRS-Khanza
- [ ] Bila kontrak API berubah: `just gen-api` sudah dijalankan
- [ ] Bila query SQL berubah: `just sqlx-prepare` sudah dijalankan
- [ ] Teks yang dibaca pengguna berbahasa Indonesia dan ada di `packages/i18n`
