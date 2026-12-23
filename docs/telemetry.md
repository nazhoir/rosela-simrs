# Registri dan statistik

Setiap fasyankes memilih sendiri. Semua pilihan mati sampai admin mencentangnya, dan tidak ada yang
terkirim sebelum itu. Rosela tidak memakai kunci lisensi atau aktivasi wajib.

| Pilihan | Yang dikirim | Kapan |
| --- | --- | --- |
| Cek pembaruan | Versi, sistem operasi, ID instalasi acak | Sekali sehari |
| Daftarkan fasyankes | Nama, jenis, kabupaten/kota, provinsi, email kontak bila diisi | Saat didaftarkan dan saat berubah |
| Tampilkan di daftar publik | Izin menampilkan nama dan kota | Terpisah dari pendaftaran |
| Statistik dasar | Versi, modul aktif, jumlah fasyankes, rentang pengguna aktif, kunjungan per bulan, tempat tidur | Sekali sebulan |

Tidak pernah dikirim: data pasien, NIK, nama pegawai, diagnosis, tindakan, resep, tagihan, alamat IP
pengguna, isi log audit.

- Tipe payload ada di `crates/telemetry` dengan `deny_unknown_fields`, dan tes
  `payload_fields_are_reviewed` gagal bila ada field baru yang belum ditinjau.
- `ROSELA_TELEMETRY=off` mematikan semua kiriman apa pun pilihan di UI.
- ID instalasi dibuat saat fasyankes pertama setuju dan dihapus saat semua pilihan dimatikan.
- Setiap perubahan pilihan tercatat di log audit.

Fase 0 menyimpan pilihan dan menampilkan pratinjau. Pengiriman dan layanan `apps/registry` di fase 1.
