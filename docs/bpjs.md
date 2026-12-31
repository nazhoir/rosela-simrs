# BPJS VClaim and the Mobile JKN queue

Rosela-SIMRS talks to BPJS Kesehatan VClaim 2.0 so that JKN patients can be served: the
registration desk checks the participant, picks the referral and issues the SEP (Surat
Eligibilitas Peserta) of the visit; a doctor issues a control letter (surat kontrol) for the next
visit; the cashier settles the visit with its SEP instead of taking money.

## Connecting a facility

1. Get the VClaim credentials from BPJS: the consumer id (cons id), the secret key, the user key,
   the gateway address for development and for production, and the TrustMark documentation.
2. In Rosela, open **BPJS VClaim** (Administrasi) and fill in the environment, the VClaim address,
   the cons id, the facility's PPK code, the secret key and the user key. The secret key and the
   user key are encrypted with the installation's data key and are never shown again; leave them
   empty to keep them.
3. Fill in the BPJS polyclinic code (kode poli, for example `INT`, `JAN`, `IGD`) of each polyclinic
   and emergency unit, and the BPJS doctor code (kode DPJP) of each doctor.
4. Turn it on, and test in the BPJS development environment first.

## How it works

- **Participant.** The desk checks a card number (13 digits) or a NIK for the visit date. Rosela
  shows the name, the status (AKTIF or not), the class, the kind of participant and the primary
  care facility, as BPJS gives them.
- **Referrals.** Referrals from primary care and from other hospitals are listed with their
  validity (90 days from the referral date); an expired one cannot be chosen.
- **SEP.** A visit registered with payer BPJS gets its SEP from a referral, from a control letter
  issued here (the SEP then carries the letter and the referral of the visit that issued it), or,
  in the emergency department, without a referral. Rosela checks the participant is active before
  asking for the SEP, and sends the polyclinic code of the visit's unit, the doctor's DPJP code,
  the initial diagnosis (ICD-10), the class the participant is entitled to and the medical record
  number. A SEP can be deleted with a reason, at BPJS and here.
- **Control letters.** On a visit with a SEP, a doctor or the desk issues a control letter for a
  later day, polyclinic and doctor (VClaim RencanaKontrol). The next visit's SEP can use it.
- **Cashier.** A BPJS visit is settled with the method "Dijamin BPJS (SEP)" and only when it has a
  SEP; cash and EDC are refused for it, and that method is refused for a self-paying visit. The
  invoice lines stay as the basis of the claim.
- **Errors.** When BPJS refuses a request, its own message is shown to the operator.

VClaim is called directly while the patient waits, not through the outbox.

## Mobile JKN online queue (Antrean Online)

The queue works in two directions. Turn it on in the **Antrean Online Mobile JKN** card of the
BPJS VClaim page, after the VClaim settings: the Antrean gateway address and user key from BPJS,
and a user name and password (at least 12 characters, stored as an Argon2id hash) that Mobile JKN
will use to call Rosela.

**Rosela to BPJS.** When a SEP is issued for a JKN outpatient visit, Rosela adds the visit to the
online queue (`antrean/add`: booking code like `20261224-PD-015`, card, NIK, polyclinic and
doctor codes, practice hours, visit kind from the SEP basis, referral or control letter number,
queue number, estimated time, quota) and then reports its steps with `antrean/updatewaktu`: task
3 when the SEP is issued (admission done), 4 when the doctor starts, 5 when the examination ends,
6 when the pharmacy reviews the prescription and 7 when the medicine is handed over. A visit
cancelled at the desk is cancelled at BPJS (`antrean/batal`). These go through the outbox, in
order: a step waits until the one before it was accepted. A refusal from BPJS is recorded on the
visit's queue entry and not retried. Emergency visits are not in the online queue.

**Mobile JKN to Rosela.** Register with BPJS this server's public address followed by
`/api/v1/jkn/{facility id}` (the page shows it), with the user name and password above. The
service answers in BPJS's envelope (`metadata.code` 200, 201 for a refusal, 202 for a patient not
known here, and a message the patient reads):

| Call          | Path                                         | What it does                                                                                                                                                                                                         |
| ------------- | -------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Token         | `GET /token` with `x-username`, `x-password` | A token valid for one hour                                                                                                                                                                                           |
| Queue status  | `POST /antrean/status`                       | Total, waiting, called and quota of a doctor's schedule on a day                                                                                                                                                     |
| Take a number | `POST /antrean`                              | Books a JKN visit on the schedule for today or up to 90 days ahead; refuses a second booking for the same day and polyclinic and a full quota; a patient with no record here gets code 202 and registers at the desk |
| Remaining     | `POST /antrean/sisa`                         | Patients ahead, the number called and the estimated wait                                                                                                                                                             |
| Cancel        | `POST /antrean/batal`                        | Cancels a booking not yet with the doctor                                                                                                                                                                            |
| Check-in      | `POST /antrean/checkin`                      | Accepted on the booked day                                                                                                                                                                                           |

Other calls carry `x-username` and `x-token`. Quotas are per schedule (Rosela does not split JKN
and non-JKN quotas); a schedule without a quota reports 999. The estimate assumes 10 minutes per
patient from the start of the schedule. Not done yet: the new-patient call (`pasien baru`), the
operating-theatre schedule calls and updating a doctor's schedule at BPJS.

## Before production

The request signature (HMAC-SHA256 of `cons_id&timestamp` with the secret key), the decryption of
answers (AES-256-CBC with a key derived from the cons id, secret and timestamp, then LZ-String) and
the VClaim 2.0 and Antrean field names follow how bridging libraries in use describe them. They were checked
only against a mock server in the tests. Check them against the TrustMark documentation and the
VClaim catalogue BPJS gives the facility, in the development environment, before production.

Not done yet: updating a SEP.

## Letters BPJS issues for a visit

Besides the SEP and the control letter, the BPJS card of a visit issues these. Each is asked of
BPJS first and kept here with its number (`integration.bpjs_letter`); deleting one with a reason
deletes it at BPJS too. They need the permission of control letters (`bpjs.control.create`).

| Letter                            | VClaim call                 | What it needs                                                                                                    |
| --------------------------------- | --------------------------- | ---------------------------------------------------------------------------------------------------------------- |
| Order letter for admission (SPRI) | `RencanaKontrol/InsertSPRI` | The day, the polyclinic or specialty and the doctor. Before there is a SEP, the card number                      |
| Referral out                      | `Rujukan/2.0/insert`        | A SEP, the facility from the reference of BPJS, the kind (full, partial, back to primary care) and the diagnosis |
| Special referral                  | `Rujukan/Khusus/insert`     | A SEP that rests on a referral; the diagnoses (the first is the primary one) and procedures                      |
| Back-referral programme (PRB)     | `PRB/insert`                | A SEP, the programme, and its medicines with how often, how much at once and how many                            |

An order letter for admission is offered when the SEP of the stay is made, from its day until a
week after it.

## Asking BPJS

**Cari di BPJS** answers questions from the reference, monitoring and search calls of VClaim and
Antrean: diagnoses, procedures, facilities, doctors, wards, regions, referrals in and out, SEPs and
their claims, the back-referral programme, the queue of a day. The answer is shown as a table with
the field names BPJS uses and is not kept. A question about one participant is written in the audit
trail. The list of questions, with their paths and parameters, is one table in
`crates/domain/src/bpjs_lookup.rs`; a new one is a line there and its label in `packages/i18n`.

## Care history (i-Care)

With i-Care set in **Layanan BPJS lain**, whoever reads the medical record opens the participant's
care history from a visit with a SEP. BPJS answers with an address of its own page, valid for a
short time; Rosela opens it in a new tab and keeps nothing. It asks with the DPJP code of the doctor
of the SEP. i-Care has its own address and user key; the consumer id and secret are those of VClaim
unless others are filled in.

## Bed availability (Aplicares)

Hospitals with wards tell BPJS how many beds of each class are free. Turn it on in the
**Ketersediaan tempat tidur (Aplicares)** card of the BPJS VClaim page, after the VClaim settings:
the Aplicares gateway address and, if BPJS gave one, a separate user key (otherwise the VClaim
user key is used). The consumer id, secret and PPK code are the VClaim ones.

- Every room of the wards is one entry at BPJS, registered with `rest/bed/create/{ppk}` and
  updated with `rest/bed/update/{ppk}`: the class code, the room code and name, the capacity
  (beds in use) and the free beds, split into men, women and both by the sex the room takes.
- Rosela sends a room through the outbox whenever one of its beds changes: an admission, a move,
  a discharge, cleaning done, a bed added or taken out of use. The worker sends the numbers as
  they are when it runs. A room taken out of use is deleted (`rest/bed/delete/{ppk}`); a room
  whose class changed is deleted under its old class code and created again.
- The card lists every room with what BPJS was last told and BPJS's refusal message, if any;
  **Kirim ulang semua kamar** sends every room again.
- Class codes: Rosela assumes VVP, VIP, KL1, KL2, KL3, ICU, ICC, NIC, PIC, HCU and ISO for its care
  classes. These, the paths, the body fields (sent as text) and the success code (Aplicares
  answers `metadata.code` 1, in plain JSON) follow public descriptions and were checked only
  against a mock server. Compare them with the Aplicares documentation BPJS gives the facility and
  change the class codes in the card where they differ.

The same counts per class, without any patient data, appear on the Rawat inap page and at the
bottom of the queue display in the lobby (`GET /api/v1/devices/display/beds`).

## Inpatient SEP

An inpatient stay of a BPJS participant gets its own SEP on the Rawat inap page, with
`jnsPelayanan` 1, no destination polyclinic (`poli.tujuan` empty) and the attending doctor as
DPJP. Its basis is usually **Rawat inap (SPRI)**: the referral is the SEP of the emergency or
outpatient visit the patient came from (`asalRujukan` 2, the hospital's own PPK code) and the
number of the admission order letter (SPRI) goes into `skdp.noSurat`. A direct admission uses a
primary care or hospital referral instead. The order letters issued here are offered; one issued
elsewhere can be typed.

## PCare, for primary care facilities

Clinics and puskesmas report JKN visits to PCare instead of issuing a SEP. Set **PCare** in
**Layanan BPJS lain**: its address, the user key, and the user name and password of the facility's
PCare account (sent as `X-authorization`; all secrets are encrypted). Then give each polyclinic and
doctor its PCare code in **Padanan kode PCare**, and drugs and tariffs where there is one.

- **Registration.** The BPJS card of a visit registers it (`pendaftaran`) with the last vital signs
  and keeps the queue number. PCare must know the participant as active.
- **Examination.** **Kirim pemeriksaan** sends the record (`kunjungan/V1`): complaint and plan from
  the last signed note, vital signs, up to three diagnoses, and what PCare wants in its own codes
  (consciousness, way of discharge, prognosis, allergies), chosen from its references. A referral to
  a hospital, with its TACC reason, goes along.
- **Medicines and procedures.** Then each medicine handed over (`obat/kunjungan`) and each procedure
  (`tindakan`) is sent. A medicine without a code goes by its name, as one outside DPHO; a procedure
  without a code is not sent and is shown as such. The doses a day are read from the prescription
  ("3 x 1"); what cannot be read counts as one.
- **Sending again** corrects the examination, sends what was refused or missing and deletes there
  what is no longer in the record. Cancelling deletes the examination and the registration.
- **Kegiatan Prolanis** records group activities for diabetes and hypertension
  (`kelompok/kegiatan`) and who came (`kelompok/peserta`).
- The references, registrations of a day and history of a participant are questions in **Cari di
  BPJS**, and so are the polyclinics and doctors of the queue for primary care (**Antrean Online
  FKTP**, a gateway of its own). Taking part in that queue is not there yet.

Codes are in `integration.bpjs_code`, visits in `integration.pcare_visit`. Paths and field names
follow the PCare catalogue as bridging applications use it and were checked only against a mock
server.

## Apotek Online

Medicines BPJS pays for besides the package of a visit are claimed at Apotek Online. Set it in
**Layanan BPJS lain** (address, user key and the pharmacy's own code) and give the drugs their
codes in **Padanan obat Apotek Online**.

- Once a prescription of a visit with a SEP is handed over, **Klaim obat** on the pharmacy page
  registers it (`sjpresep/v3/insert`) with the kind of claim: chronic, back-referral programme or
  chemotherapy, and whether it may be repeated without a new prescription (iterasi).
- Then each medicine is sent (`obatnonracikan/v3/insert`, or `obatracikan/v3/insert` for a part of a
  compounded one) with how many are claimed and how many days they last. For chronic medicine
  Rosela proposes what is left after seven days, which the package pays; the pharmacist can change
  it, but not above what was handed over.
- A medicine without a code is not sent and is shown as such; **Kirim obat yang belum** sends what
  BPJS does not have yet. Deleting a claim (`hapusresep`) leaves the handover as it is.
- **Klaim obat BPJS** lists claims by the day of the handover, with their value at the pharmacy's
  own prices and the day the medicines run out. **Menunggu iterasi** shows repeatable ones the
  patient has not come back for, the most urgent first.

Paths and field names follow the Apotek Online catalogue as bridging applications use it and were
checked only against a mock server.

## INA-CBG claims (E-Klaim)

Claims are grouped with the hospital's own E-Klaim installation (the INA-CBG grouper from the
Ministry of Health), which runs on the hospital's network and sends the claims on to BPJS. Turn
it on in **Klaim INA-CBG → Pengaturan E-Klaim**: the address of its web service (for example
`http://eklaim.local/E-Klaim/ws.php`), the encryption key from the E-Klaim setup (64 hex
characters, stored encrypted and never shown again), the NIK of the coder registered in E-Klaim
and the hospital's INA-CBG tariff code.

- Every request is `{"metadata": {"method": ...}, "data": {...}}`, encrypted with AES-256-CBC
  under the key with a random IV, signed with the first 10 bytes of HMAC-SHA256 of the ciphertext
  and sent as Base64 between `----BEGIN ENCRYPTED DATA----` and `----END ENCRYPTED DATA----`.
  Answers are read the same way; `metadata.code` 200 is success.
- **Grouping** calls `new_claim` the first time, then `set_claim_data` (dates, `jenis_rawat`,
  `kelas_rawat`, `discharge_status`, diagnoses and procedures joined with `#`, `tarif_rs` in the
  18 categories, the DPJP, `kode_tarif`, `payor_cd` JKN and the coder's NIK) and `grouper` with
  stage 1. Rosela keeps `cbg.code`, `cbg.description` and `cbg.tariff`.
- **Finalkan** calls `claim_final`, **Buka kembali** `reedit_claim` and **Kirim ke BPJS**
  `send_claim_individual`.
- The hospital's charges are taken from the invoice lines of the visit and, for an admission, of
  the visit before it: registration, consultations and doctors' visits go to `konsultasi`,
  procedures to `prosedur_non_bedah`, operations to `prosedur_bedah`, drugs to `obat`,
  laboratory to `laboratorium`, radiology to `radiologi` and beds to `kamar`.
- Method names, field names and the encryption follow the published E-Klaim web service manual
  and were checked only against a mock server in the tests. Check them in the hospital's own
  E-Klaim test installation before the first real claim.

The charges of a visit go to the tariff groups of E-Klaim by their kind: a procedure is non-surgical, a
room is a room. A tariff that belongs elsewhere, such as nursing care, blood or rehabilitation, gets its
group on the page **Tarif**. The report "Reklasifikasi tagihan per kunjungan" shows the charges of BPJS
visits in the same groups.

## The medical record of a claim

_Klaim_, _Rekam medis ke BPJS_ lists the visits with an SEP. _Lihat_ puts the record of a visit
together from what is signed and final: the notes, the diagnoses and procedures, the prescriptions,
the validated laboratory results, the radiology reports, the allergies and, for a stay, the discharge
summary. _Kirim_ sends it to the e-RM service of BPJS (Smart Klaim) as a FHIR document, compressed and
encrypted. It can be sent again after a correction. The document is not stored here; the answer of
BPJS is, and every look and every send is in the audit trail.

- The connection is _Rekam medis elektronik (Smart Klaim)_ under _BPJS_, _Layanan lain_, with a user key of
  its own. It shares the consumer id of VClaim unless it is given another.
- The visit has to be over, with a signed note and a diagnosis. Other gaps, such as a doctor without a
  NIK, are shown but don't stop it.
- _Istilah SNOMED CT_ gives the diagnoses and procedures in use here their SNOMED CT term, which goes
  along with the ICD code. SNOMED CT is not part of Rosela: look terms up in its browser, under the
  licence the country has.

It was built against a mock server only. BPJS departs from FHIR in places (see
`crates/app/src/bpjs_record.rs`); send one visit to its development service first and read its answer.
