# Phase 1: outpatient MVP

Phase 1 serves general (self-paying) outpatients at one facility: registration, the polyclinic
queue, the doctor's examination, the outpatient pharmacy, the cashier and the SATUSEHAT
submission of each visit. Its exit criterion: a pilot runs at one clinic or class D hospital.

BPJS (VClaim, Mobile JKN queue), emergency, laboratory, radiology and pharmacy stock are phase 2.
QRIS, virtual accounts and bank reconciliation are phase 3.

## Done

| Part | Contents |
| --- | --- |
| Patients | Identity as Permenkes 24/2022 article 14 asks for it (NIK, or why there is none; name, birth, sex, religion, education, occupation, marital status, address, mother's name, emergency contact); medical record numbers per facility (`00-12-48-35`), never reused; search by record number, NIK or at least three letters of the name, NIK masked in results; opening a record, searching and every correction are written to the audit log without what was typed; no DELETE grant on patient data |
| Practitioners | Employees marked as doctor, specialist, dentist, nurse, midwife or pharmacist, with NIK and SATUSEHAT ID |
| Practice schedules | Practitioner, polyclinic, weekday, hours and an optional quota per session |
| Visits | Registration for today with a queue number per polyclinic per day (`PD-015`, the unit's prefix), quota checks, one open visit per patient per polyclinic per day, cancellation with a reason; the facility's own time zone (WIB, WITA or WIT) decides the day |
| Roles | New system roles: Petugas pendaftaran, Perawat, Dokter, Apoteker, Kasir |
| Queue and triage | Vital signs at triage (blood pressure, pulse, respiration, temperature, SpO2, weight, height, BMI, pain) checked against plausible ranges, corrections kept as new entries; a patient becomes ready for the doctor after triage; call, call again, skip, call back, start and finish the examination; "call next" takes the first patient who is ready, otherwise the first waiting; live queue events over SSE (`/facilities/{id}/queue/events`) |
| Queue display | `GET /devices/display/board` and live calls over SSE for paired queue displays, numbers and initials only; the call is spoken on the device in Indonesian (Web Speech), the last numbers stay on screen while offline |
| Kiosk (APM) | Returning patients type their record number or NIK with their birth date (both must match; a wrong pair looks like an unknown patient; 20 tries a minute per kiosk), choose the polyclinic and the doctor of today, and print the queue ticket; new and BPJS patients go to the desk |
| Web | Pendaftaran (returning and new patients, polyclinic and today's schedules, queue ticket), patient record with corrections and visit history, today's visits, Antrean poli with triage and calls (live), practice schedules, practitioner fields on employees, queue prefix on units |

## Not done yet

- Examination: assessment, CPPT/SOAP, ICD-10 diagnoses, ICD-9-CM procedures, e-prescriptions.
- Outpatient pharmacy, cashier (cash and EDC reference), SATUSEHAT submission.
- Registry submissions and the `apps/registry` service.
