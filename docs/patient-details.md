# Patient details

What a facility may record about a patient beyond the identity of Permenkes 24/2022: ethnic group,
language, disabilities, employer, membership of the armed forces (TNI) or the police (POLRI), and a
note for the staff. Everything is optional, and registering a patient does not ask for it.

- **Where:** _Data tambahan_ on the page of the patient. The note also shows at registration, once the
  patient is picked. It is not a clinical note and is not part of the medical record.
- **Suggestions:** ethnic group, language, employer, grade, rank, unit and position take any text and
  suggest what was typed before. Reports ignore the difference between capitals and small letters.
- **Force:** a force needs a status (serving, retired, civil servant or family), and a grade, rank,
  unit and position are only kept with a force.
- **Rights:** `patient.patient.read` to see it, `patient.patient.manage` to change it. The audit trail
  says that the details changed (`patient.detail.update`), not to what.
- **Reports:** each field is a dimension of every dataset about patients, except disability, which is
  left out of the datasets about money. Ready-made reports are in the groups _Kunjungan_ and
  _TNI dan POLRI_.

The table is `patient.detail`, one row a patient, kept apart from `patient.patient`.
