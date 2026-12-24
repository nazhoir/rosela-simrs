# Mobile app for doctors and nurses

The Expo app (`apps/mobile`, Android and iOS) is for the round: going through one's patients at
the bedside or in the clinic, reading the record, recording vital signs and writing CPPT.

## Set up

- Build the app with the hospital's API address in `EXPO_PUBLIC_ROSELA_API_URL` (or `extra.apiBaseUrl`
  in `app.json`).
- Link each doctor's and nurse's account to their employee record: **Pengguna**, edit the user,
  **Data pegawai**. One employee record belongs to one account per facility. The link also gives
  CPPT notes the author's profession.

## What it does

- **Visite**: "Pasien saya" lists the open visits whose doctor is the user's employee record, today
  and those still open from yesterday (an emergency patient past midnight). A nurse picks a unit
  (polyclinic or emergency department) to see all of its open visits. Each patient shows the queue
  number, the latest vital signs and the CPPT state (no note yet, the number of signed notes, or an
  unsigned draft of the user's). Pull down to refresh.
- **Rekam medis**: allergies first, the latest vital signs, diagnoses and the signed CPPT notes.
  Opening it is logged as on the web.
- **Tanda vital**: the same values as on the web, checked by the server.
- **CPPT**: SOAP, saved as a draft on the server and signed with a confirmation. A signed note does
  not change; corrections (within 2 x 24 hours) are made on the web.

Sign-in uses the same accounts and second factor as the web. Tokens are kept in the device's secure
storage; clinical data is not stored on the phone.

## Not yet

Inpatient wards and beds do not exist yet, so the round list covers outpatient and emergency
visits. Diagnoses, orders and prescriptions are written on the web.
