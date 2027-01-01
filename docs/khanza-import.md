# Importing from SIMRS-Khanza

`roselactl import-khanza` copies a facility's data from its SIMRS-Khanza database (MySQL or
MariaDB) into one Rosela facility. It only reads the old database and can be run as often as
needed: each run adds what is new and never duplicates.

## Before you start

1. Make a copy of the old database and import from the copy, at least for the first runs.
2. Create an account that may only read it:

   ```sql
   CREATE USER 'rosela_read'@'%' IDENTIFIED BY '...';
   GRANT SELECT ON sik.* TO 'rosela_read'@'%';
   ```

3. Set up the facility in Rosela and import ICD-10 (`roselactl import-icd10`); diagnoses whose code
   is not in Rosela's list are refused.
4. Polyclinics and doctors already set up in Rosela are reused when their code (`kd_poli`) or
   employee number (`kd_dokter`) matches; the others are created.

## Running

The source is read from an environment variable, so the password stays out of the shell history:

```sh
export ROSELA_KHANZA_URL='mysql://rosela_read:...@db-lama:3306/sik'
roselactl import-khanza --facility RSC --rejects refused.csv           # dry run
roselactl import-khanza --facility RSC --rejects refused.csv --apply   # import
```

Without `--apply` nothing is kept: the run does everything in a transaction that is rolled back
and prints what would be imported and refused. `--stage` runs only some stages (`master`,
`patients`, `encounters`, `medical_records`, `covid19`), each of which needs the ones before it. The
refused rows go to the CSV file with their old key and the reason, for the medical records team.
A real run commits page by page, so a stopped run can simply be started again. It is recorded in
the audit log.

The importer first checks that every table and column it reads is there, and stops with a list of
what is missing when the database has another layout.

## What is imported

| Stage           | From                                  | Into                                                                                                                                                               |
| --------------- | ------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| master          | `poliklinik`, `dokter`, `databarang`  | outpatient units, employees (doctor, specialist or dentist from the speciality), the drug list (form guessed from the unit, outpatient price)                       |
| patients        | `pasien` with region names            | patients with their record number (`000123` becomes `00-00-01-23`), NIK, identity and social data; new registrations continue after the highest imported number    |
| encounters      | `reg_periksa` (outpatient)            | finished or cancelled visits on their old date and time, with doctor and payer (BPJS or self-pay), marked as imported                                               |
| medical_records | `diagnosa_pasien`, `pemeriksaan_ralan` | coded diagnoses (first priority as the primary one), vital signs within plausible ranges, the examination as a signed CPPT note with its author's name, allergies |

| covid19 | `deteksi_dini_corona`, `pasien_corona` with `diagnosa_corona`, `perawatan_corona` with `inacbg_noklaim_corona`, `surat_keterangan_covid` | signed clinical forms: screening, case register, care of Covid-19 patients, certificate (see below) |

Refused, with the reason in the CSV file: patients without a valid birth date or record number,
or whose NIK or record number is already taken; visits of refused patients, a second visit to the
same polyclinic on the same day, and inpatient stays; diagnoses with codes outside Rosela's
ICD-10 list.

Patients without a valid NIK are imported with the reason "Belum tercatat di data lama", so the
desk can complete it at the next visit. Visits of other insurers count as self-pay (the report
gives their number). Imported entries are recorded under an account that cannot sign in; each
note keeps its original author's name.

## Covid-19 records

They are found in the patient's forms, in the form register and in the reports about Covid-19,
next to new ones. The words of the time (ODP, PDP, OTG) stay as they were.

- Inpatient stays are not imported, and most of these patients were inpatients. Their records are
  imported all the same and carry the old registration number instead of a visit. The report
  counts them.
- A case belongs to a patient and not to a registration. It is linked to the registration on the
  day of admission, or else carries the record number.
- The old program always stored a date of first symptoms and of arrival. They are left out where
  the record has no symptom or no journey.
- The address, phone number and identity number that were reported with a case are kept on the
  case. They do not change the patient's own data.
- A database from before the pandemic lacks these tables. The report says which were not there.

Records of refused patients are refused too. Imported forms cannot be changed.

## Not imported yet

Inpatient stays, ward data, billing and payments, laboratory and radiology results, prescriptions
and dispensing, stock, and SATUSEHAT IDs. The table layout read is the one commonly found in
SIMRS-Khanza databases; the tests use a small sample written for this project
(`crates/migrate-khanza/sample/khanza-sample.sql`, made-up data), so run a dry run on a copy of
your own database and check the refused rows before importing.
