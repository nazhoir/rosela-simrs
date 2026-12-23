# apps/registry (fase 1)

Layanan registri milik proyek (Axum + PostgreSQL kecil) yang menerima kiriman opt-in dari instalasi
Rosela: cek pembaruan, pendaftaran fasyankes, dan statistik dasar. Tidak dipasang di rumah sakit,
tidak menyimpan alamat IP pengirim, dan menghapus instalasi yang diam selama 12 bulan.

Fase 0 hanya menyiapkan sisi instalasi (crate `rosela-telemetry`, saklar `ROSELA_TELEMETRY=off`,
langkah wizard dan menu Pengaturan). Lisensi: AGPL-3.0-or-later.
