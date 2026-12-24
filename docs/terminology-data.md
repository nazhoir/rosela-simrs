# Terminology data

ICD-10, ICD-9-CM, LOINC and KFA codes are published by others under their own terms of use. The
files are not stored in this repository and are not covered by the code licence.

## ICD-10

Prepare a CSV with a `code,display` header row from the official source that applies to your
facility, then import it:

```sh
roselactl import-icd10 --file icd10.csv --version 2019
```

The import runs in one transaction: if any row is invalid, nothing is saved. The most recently
imported version becomes the active version for search.

## ICD-9-CM

Procedures in the examination are coded with ICD-9-CM volume 3. The file has the same shape
(`code,display`, codes such as `89.0` or `96.04`):

```sh
roselactl import-icd9cm --file icd9cm.csv --version 2010
```

LOINC and KFA follow with the modules that need them.
