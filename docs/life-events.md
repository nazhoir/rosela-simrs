# Births, deaths and immunisations

## Births

A birth is recorded in a visit of the mother, on her examination page.

- A child born alive gets a patient record at once: named after the mother (_Bayi Ny. …_, numbered for a
  multiple birth), with her address and phone, and "newborn" as the reason for having no NIK. The name
  and the NIK are corrected in the record of the child once the family has them.
- A stillborn child gets no record, only the entry in the register.
- A mistake is taken back with a reason. The record of the child stays, because it may be in use.
- The certificate is the clinical form _Surat keterangan lahir_.

## Deaths

`patient.death` holds one row for a patient who died, with the causes from the direct one down to the one
it began with, as on the medical certificate of cause of death.

- A discharge or an emergency disposition that ends in death records it by itself. The causes are filled
  in afterwards on the page of the patient.
- A death elsewhere is recorded on the page of the patient.
- From then on no visit can be registered and no appointment made for this patient, at the desk or at the
  kiosk. An emergency arrival is never refused.
- A death recorded for the wrong patient can be removed, with the reason in the audit trail. One that a
  visit ended with belongs to that visit and cannot.
- The front office sees that a patient died and when, not of what.
- The migration takes over the deaths that discharges and dispositions had recorded before.

## Immunisations

A list on the page of the patient, given here or copied from a card. The vaccine is picked from a list or
typed; a name typed once is offered the next time. Nothing goes to the national immunisation system.

## On one sheet

- _Resume medis_ prints one visit from what is signed in the record: complaint, findings, results,
  diagnoses, procedures, drugs and plan. Unsigned notes stay out.
- _Ringkasan riwayat_ lists the last hundred finished visits with diagnoses, procedures and drugs, for
  the doctor who sees the patient next.

Both are opened from the examination and leave an entry in the audit trail.

## Radiation dose

Whoever performs an X-ray can write down the tube voltage, the charge, the number of exposures and the
dose in the unit the modality shows. Doses in different units are never added up: the report has the unit
as a column of its own.

## Rights

| Permission | Granted at first to |
| --- | --- |
| `patient.birth.manage` | who writes notes |
| `patient.death.manage` | who writes notes |
| `emr.immunization.write` | who writes notes |
| `emr.record.read` | sees the registers, the résumé and the overview |
