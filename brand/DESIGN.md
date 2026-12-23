# Logo Rosela-SIMRS — panduan pemakaian

Panduan ini untuk siapa pun (manusia atau AI) yang memasang logo Rosela-SIMRS di aplikasi, situs, dokumen atau cetakan.

## Makna

Simbolnya bunga rosela (*Hibiscus sabdariffa*) dengan lima kelopak yang melengkung searah, seperti bunga yang sedang mekar. Pusatnya bulatan merah tua dengan satu titik kuning sari. Nama yang dipakai: **Rosela** (tebal) dan **SIMRS** (lebih kecil, merah rosela) sebagai keterangan.

## Warna

| Nama | Hex | Dipakai untuk |
| --- | --- | --- |
| Merah rosela | `#A3123F` | kelopak di latar terang, latar ikon aplikasi, tulisan SIMRS |
| Merah tua | `#5C0A24` | inti bunga di latar terang dan di ikon aplikasi |
| Kuning sari | `#F2B233` | titik sari (selalu sama di semua tema) |
| Tinta | `#1F1416` | tulisan "Rosela" di latar terang |
| Merah malam | `#F0547F` | kelopak dan tulisan SIMRS di latar gelap |
| Inti malam | `#3A1621` | inti bunga di latar gelap |
| Tinta malam | `#F5EEEF` | tulisan "Rosela" di latar gelap |
| Hijau daun | `#1D7A46` | warna pendamping di antarmuka, tidak dipakai di logo |

Warna ini sama dengan `packages/tokens/theme.css` (`--primary` terang `#A3123F`, gelap `#F0547F`).

## Huruf

Plus Jakarta Sans (Tokotype, lisensi SIL Open Font License 1.1, berkas lisensi di `brand/sumber/fonts/OFL.txt`). "Rosela" memakai Bold, "SIMRS" memakai SemiBold. Di semua berkas logo, tulisan sudah diubah menjadi garis (path), jadi tidak perlu memasang huruf untuk menampilkannya.

## Versi dan kapan dipakai

Semua berkas induk ada di `brand/svg/`:

| Berkas | Kapan |
| --- | --- |
| `rosela-logo-horizontal-*.svg` | Kepala aplikasi, situs, kop surat, dokumen. Pilihan utama. |
| `rosela-logo-tumpuk-*.svg` | Ruang yang tinggi dan sempit: halaman masuk, layar pembuka, spanduk tegak. |
| `rosela-simbol-*.svg` | Ruang kecil atau persegi, bila nama sudah tertulis di dekatnya. |
| `rosela-tulisan-*.svg` | Hanya tulisan, misalnya di catatan kaki. |
| `rosela-ikon-aplikasi*.svg` | Ikon aplikasi: `-aplikasi` (sudut membulat), `-penuh` (persegi penuh untuk iOS, Play Store, maskable), `-kecil` (versi tebal untuk 16–48 px), `-terang` (latar putih). |

Salinan yang sudah terpasang di aplikasi:

| Tempat | Isi |
| --- | --- |
| `apps/web/static/`, `apps/kiosk/static/` | `favicon.svg` (berganti warna di mode gelap), `favicon.ico`, `apple-touch-icon.png` (web), simbol dan logo di `brand/` |
| `apps/desktop/src-tauri/icons/`, `apps/kiosk/src-tauri/icons/` | Ikon Tauri, termasuk `icon.ico` dan `icon.icns` |
| `apps/mobile/assets/` | Ikon Expo, ikon adaptif Android (latar `#A3123F`), gambar pembuka, favicon |

Akhiran tema: `-terang` untuk latar terang, `-gelap` untuk latar gelap, `-hitam` dan `-putih` untuk satu warna (stempel, faks, cetak hitam putih, cetak di atas foto). Pada versi satu warna, titik sari menjadi lubang.

## Ruang kosong dan ukuran minimum

- Sisakan ruang kosong di sekeliling logo minimal selebar **diameter inti bunga** (bulatan merah tua). Jangan ada teks atau tepi lain di dalamnya.
- Simbol: minimal 24 px di layar. Di bawah 48 px pakai `rosela-ikon-aplikasi-kecil.svg` atau `web/favicon.svg`, yang celah kelopaknya lebih lebar supaya tetap terbaca.
- Logo horizontal: minimal tinggi 28 px di layar, atau 8 mm di cetakan.

## Yang tidak boleh

- Mengubah warna di luar tabel di atas, termasuk memberi gradasi atau bayangan.
- Memutar, memiringkan, menarik atau mencerminkan simbol (arah putaran kelopak adalah bagian dari logo).
- Menyusun ulang tulisan, mengganti huruf, atau menulis "Rosela-SIMRS" dengan tanda hubung di dalam logo.
- Meletakkan versi berwarna di atas foto atau latar ramai; pakai versi putih atau hitam.
- Memakai kelopak merah rosela di atas latar merah; pakai ikon aplikasi (kelopak putih).

## Membuat ulang

Semua berkas dibuat oleh `brand/sumber/generate.mjs` (Node 20 atau lebih baru):

```
cd brand/sumber
npm install
node generate.mjs out
```

Hasilnya di `brand/sumber/out/` (tidak di-commit): `svg/`, `png/`, `web/`, `tauri/`, `expo/` dan `kiosk/` (layar pembuka 1920×1080 dan 1080×1920). Salin yang berubah ke tempat di tabel atas.

Bentuk kelopak, celah dan warna diatur di bagian atas berkas itu (`STD`, `KECIL`, `W`).
