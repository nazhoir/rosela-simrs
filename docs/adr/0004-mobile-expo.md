# ADR 0004: Mobile dengan Expo, desktop dan kiosk dengan Tauri 2

Status: diterima (23 Des 2026)

Aplikasi mobile memakai Expo (React Native) karena modul perangkatnya matang. Desktop dan kiosk
memakai Tauri 2 yang membungkus build statis web. Lapisan di bawah UI (klien API, validasi, teks,
token desain) dibagi ke semua klien; komponen UI mobile ditulis terpisah.
