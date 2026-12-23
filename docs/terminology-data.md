# Data terminologi

Kode ICD-10, ICD-9-CM, LOINC dan KFA diterbitkan pihak lain dengan ketentuan pemakaiannya sendiri.
Berkasnya tidak disimpan di repo ini dan tidak ikut lisensi kode.

## ICD-10

Siapkan CSV dengan baris judul `code,display` dari sumber resmi yang berlaku untuk fasyankes Anda,
lalu impor:

```sh
roselactl import-icd10 --file icd10.csv --version 2019
```

Impor berjalan dalam satu transaksi: bila ada baris yang tidak valid, tidak ada yang tersimpan.
Versi yang diimpor terakhir menjadi versi aktif untuk pencarian.

ICD-9-CM, LOINC dan KFA menyusul bersama modul yang membutuhkannya.
