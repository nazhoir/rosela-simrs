# Around a visit

Appointments, referrals, consultations and scanned documents.

## Appointments

_Janji temu_ lists who comes on a day. An appointment is for a patient on record, or for someone new
with a name and a phone number, up to a year ahead.

- **Quota:** an appointment holds a place in the quota of the doctor's schedule from the moment it is
  made. Visits, appointments and Mobile JKN bookings count together (`visit::count_on_schedule`).
- **Arrival:** _Datang_ makes the visit and gives the queue number. Someone new gets a patient record
  first. A patient with an appointment who is registered at the desk or the kiosk without a word about
  it takes the place the appointment held, and the appointment closes.
- **Absent** is worked out: an appointment still open after its day.
- Nothing is sent to the patient. The phone number is there to call when a doctor is away.

## Check-ups for companies

A company books a check-up for its people in one go (page "MCU perusahaan"): the company, a polyclinic,
a day and a pasted list of names, phone numbers and employee numbers. The company is one of the
guarantors. Each person gets an appointment without a doctor's schedule, so on the day they are
registered, queue and are seen like anyone else, and a new patient record is only made when they come.

What the company pays is put on its account at the cashier, person by person, and billed together (see
[Receivables](receivables.md)). When the results of a person are ready, the desk marks it on the booking.

The doctor fills in the form "Pemeriksaan kesehatan berkala (medical check-up)". It ends in whether the
person is fit for the work. The booking shows a company nothing about health, and a report to a company
should name fitness and restrictions, not a diagnosis.

## Referrals

`visit.referral` holds the letter a patient came with (one a visit) and the facilities a patient was sent
to, which get a number of ours (`RJ`). The letter itself is the clinical form _Surat rujukan_. BPJS
referrals stay in the BPJS module, and one can go out through [Sisrute](kemkes.md). A mistake is voided with a reason, never changed.

## Consultations

A doctor asks another for an opinion, or a nurse reports to a doctor in four parts (SBAR). Any doctor
can answer, because the one who was asked may be away; the answer carries the name of who gave it. An
answer is part of the record and is not changed afterwards, which the database enforces.
_Konsultasi_ lists those still open first, the urgent ones at the top.

## Scanned documents

PDF, JPEG, PNG and WebP up to 10 MB, kept with the patient and, when added there, with the visit.

- The kind is read from the first bytes, not from what the browser says.
- The content is in the database (`emr.file_content`), so a backup holds it and the rules about
  facilities count for it. Plan the disk for it: a thousand scans of 1 MB are a gigabyte.
- Whoever reads medical records sees every document. The front office sees what it added itself.
- Opening one is in the audit trail (`emr.file.read`). Removing one takes a reason and hides it; the
  content stays in the database.
- Documents are not checked for viruses and are not sent anywhere.

## Rights

| Permission | Granted at first to |
| --- | --- |
| `visit.visit.manage` | who registers visits; appointments need nothing else |
| `visit.referral.manage` | who registers visits or writes notes |
| `emr.consultation.request` | who writes notes |
| `emr.consultation.answer` | who writes diagnoses |
| `emr.file.manage` | who registers visits or writes notes |
