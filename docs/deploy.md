# Pemasangan di server

Bentuk bawaan: Docker Compose di satu server rumah sakit. Hanya Caddy (port 80/443) yang terbuka;
API, PostgreSQL dan Redis ada di jaringan internal Docker.

```sh
cp infra/.env.example infra/.env
# Isi POSTGRES_PASSWORD (acak, panjang) dan ROSELA_DATA_KEY:
docker run --rm --entrypoint roselactl ghcr.io/OWNER/rosela-api gen-key
docker compose -f infra/compose.yaml --env-file infra/.env up -d
docker compose -f infra/compose.yaml logs api | grep setup_token
```

Buka `https://ROSELA_DOMAIN/setup`, masukkan token pemasangan dari log, lalu buat fasyankes
pertama dan akun admin. Setelah masuk, aktifkan verifikasi dua langkah di **Keamanan akun**.

Sebelum image dirilis ke GHCR, bangun dari sumber:

```sh
docker compose -f infra/compose.yaml --env-file infra/.env build
```

## Kunci data

`ROSELA_DATA_KEY` mengenkripsi rahasia di database (saat ini rahasia TOTP). Simpan salinannya di
tempat aman di luar server. Tanpa kunci ini, MFA semua pengguna harus diatur ulang.

## Impor ICD-10

```sh
docker compose -f infra/compose.yaml run --rm -v "$PWD/icd10.csv:/icd10.csv:ro" \
  --entrypoint roselactl api import-icd10 --file /icd10.csv --version 2019
```

## Belum tersedia

Backup otomatis (pgBackRest/WAL-G ke lokasi lain, sesuai Permenkes 24/2022 Pasal 20) dan
`roselactl upgrade` masuk sebelum pilot. Sampai saat itu, lakukan `pg_dump` terjadwal secara manual.
