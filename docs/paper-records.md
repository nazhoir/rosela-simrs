# Paper medical record folders

Schema `filing`, page _Berkas rekam medis_ (`/paper-records`). For facilities that still keep paper beside the
electronic record. Nothing here changes, hides or deletes an electronic record.

## Folders

- A folder is registered when it is first sent off, lent or shelved. _Daftarkan berkas lama_ registers one for
  every patient up to a day, once, when a facility starts.
- It has a place (room, cabinet, shelf, typed freely) and a status: active, inactive or destroyed.
- Scanning a patient card finds the patient.

## The way for a visit

- For each visit: sent, received at the clinic, gone to the ward, back on its shelf, or not found. Each step has
  a time and who recorded it. Only steps that can follow the last one are offered.
- A step recorded by mistake is taken back with _Urungkan_. It stays in the table, marked as undone.
- There is one folder per patient. Back on its shelf for one visit, it is back for all.
- Preparation time runs from registration until the folder was first sent. _Rekap mutasi_ gives the average and
  the median by clinic for a period.

## Loans

- Outside a visit a folder is lent to someone, for a purpose, until a day. A folder that is lent is not sent
  off, and one that is away for a visit is not lent.

## Retention

- Each facility sets the years without a visit after which a folder becomes inactive (5 at first) and after
  which it may be destroyed (25 at first).
- [Minister of Health Regulation 24 of 2022](https://peraturan.bpk.go.id/Details/245544/perm), article 39, has
  electronic medical record data kept for at least 25 years since the last visit. It does not speak of paper,
  and article 46 revoked Regulation 269 of 2008, which did. So 25 is what Rosela starts with, and the page warns
  below it. What applies to the paper of a facility is for the facility to settle.
- The last visit is the last that was not cancelled. Admissions count until discharge. Patients without visits
  count from the day they were registered.
- A folder can be held, with a reason. Held, lent and away folders cannot be destroyed.
- Destruction is recorded with the number of the signed minutes, the day, the method, the team and what was
  kept. One folder that is not due stops the whole list. It cannot be undone; a patient who comes back gets a
  new folder.
- _Hasil pindai_ counts the documents scanned into the electronic record, to check before paper goes.

## Completeness

- _Kelengkapan_ shows for each visit whether the electronic record has a triage (emergency department), a signed
  note, a nursing and a medical assessment, a diagnosis, a procedure and a discharge summary (admissions). It
  never shows what they say.
- _Hanya yang belum lengkap_ leaves out the medical assessment and the procedure, which not every visit needs.

## Permissions

| Permission                | For                                                    |
| ------------------------- | ------------------------------------------------------ |
| `filing.folder.read`      | See all of the page                                    |
| `filing.folder.manage`    | Record movements and loans, and where folders are kept |
| `filing.retention.manage` | Retention years, inactive and held folders, destruction |

The role _Petugas rekam medis_ has all three. Front desk staff and nurses have the first two.
