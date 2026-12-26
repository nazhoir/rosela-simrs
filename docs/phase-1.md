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
| Queue display | `GET /devices/display/board` and live calls over SSE for paired queue displays, numbers and initials only; the call is spoken on the device in Indonesian from a voice pack of reusable clips (see devices.md), the last numbers stay on screen while offline |
| Kiosk (APM) | Returning patients type their record number or NIK with their birth date (both must match; a wrong pair looks like an unknown patient; 20 tries a minute per kiosk), choose the polyclinic and the doctor of today, and print the queue ticket; new and BPJS patients go to the desk |
| Examination | CPPT in SOAP form, saved as a draft while the doctor types and signed with the author's name and profession; a signed note is never edited, only corrected by its author within 48 hours as a new note that names the reason, the old one stays visible as replaced; nurses and doctors write their own notes |
| Diagnoses and procedures | ICD-10 diagnoses (one primary, any secondary, new or old case) and ICD-9-CM procedures with an optional tariff, both searched from the imported code sets; a wrong entry is taken out with a reason, never deleted; a visit can only finish with a primary diagnosis |
| Allergies | Per patient, shown at the top of every examination |
| Formulary | Drugs of the facility with dosage form, strength, unit, price and KFA code (Daftar obat); stock is phase 2 |
| E-prescription | One prescription per visit, items with dose, frequency, route and quantity; it goes to the outpatient pharmacy when the examination finishes, an empty draft is dropped |
| ICD-9-CM | `roselactl import-icd9cm` loads the WHO/Kemenkes ICD-9-CM file the facility holds, as for ICD-10 |
| Outpatient pharmacy | Prescriptions arrive live when the examination finishes; the pharmacist reviews each one (telaah resep: administrative, pharmaceutical and clinical checks, all must pass; a prescription with a problem goes back to the prescriber in person or by phone, as a sent prescription cannot be changed in phase 1), prints drug labels and hands it over with drug information (PIO) to the patient or a relative; less than prescribed needs a reason; each drug's price is fixed at handover for the cashier; opening a prescription is written to the audit log |
| Cashier | The flow is polyclinic, pharmacy, cashier: a visit can be paid once its examination finished and its drugs were handed over. The invoice (`INV-2612-00381`, numbered per facility per month, never reused) gathers the polyclinic's registration and consultation tariffs (chosen per polyclinic on the Tarif page), procedures that carry a tariff and the drugs handed over at the price of the handover. It is paid in full, in cash with change, or by card on the facility's EDC terminal, keeping only the terminal's approval code (anything that looks like a card number is refused). If the total changed since it was shown, nothing is paid. A supervisor can void an invoice with a reason, then a new one is prepared; money goes back outside the system. Every step is in the audit log; billing data is never deleted |
| SATUSEHAT | Per facility: on or off, environment, the two base URLs from the SATUSEHAT documentation, Organization ID, client ID and client secret (encrypted with the data key, never shown again), and the SATUSEHAT Location of each polyclinic. A finished visit is queued in the same transaction and sent by the worker through the outbox as one FHIR transaction bundle: Encounter (ambulatory, with arrived, in-progress and finished), Condition (ICD-10), vital sign Observations (LOINC, UCUM), Procedure (ICD-9-CM) and, for drugs with a KFA code, Medication and MedicationRequest. Patient and practitioner are found by NIK and their SATUSEHAT ids are kept. Problems a person must fix (patient without NIK, unknown NIK, practitioner without NIK, polyclinic without Location, rejected data) are shown with what to do and can be sent again; network trouble is retried with backoff. Each visit is sent once; entries corrected afterwards are not sent again in phase 1. See [SATUSEHAT](satusehat.md) |
| Registry | The worker sends what each facility opted into, exactly as **Lihat contoh data** shows it: the update check daily, the facility registration when it changes or weekly, statistics in ranges monthly, and a withdrawal when a facility turns registration off. Facilities appear under a reference derived from the installation and facility ids, never the id itself. Nothing is sent with `ROSELA_TELEMETRY=off` or while `ROSELA_REGISTRY_URL` is empty. Admins see a notice on the home page when the registry reports a newer release. The registry service itself is `apps/registry` |
| Web | SATUSEHAT (connection, connection test, Locations, today's submissions with problems and send again) |
| Web | Kasir (waiting for payment, not ready yet, paid; the day's takings; invoice by group; cash and EDC; receipt; void) and the polyclinic tariffs on Tarif |
| Web | Farmasi rawat jalan (work list by status, review, labels, handover) |
| Web | Pemeriksaan (`/exam/{visit}`: SOAP with the triage vital signs, diagnoses, procedures, prescription, allergies, signed notes and corrections, visit history), opened from Antrean poli with "Mulai periksa"; Daftar obat |
| Web (earlier) | Pendaftaran (returning and new patients, polyclinic and today's schedules, queue ticket), patient record with corrections and visit history, today's visits, Antrean poli with triage and calls (live), practice schedules, practitioner fields on employees, queue prefix on units |

## Not done yet

- Charges added after payment (a procedure coded within the 48-hour correction window) are not billed; QRIS, virtual accounts, split payments, cashier shifts and reconciliation are phase 3.
- The project still has to choose and publish the registry's address (`ROSELA_REGISTRY_URL`) and run `apps/registry` there.
