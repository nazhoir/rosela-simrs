# ADR 0002: Satu biner API modular, bukan microservice

Status: diterima (23 Des 2026)

API dan worker adalah satu biner Rust (`rosela-api serve` dan `rosela-api worker`) dengan modul
yang batasnya jelas. Mudah dipasang di RS kecil, dan bisa dipecah nanti bila perlu.
