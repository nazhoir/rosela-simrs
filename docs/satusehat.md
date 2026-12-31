# SATUSEHAT

Rosela-SIMRS sends every finished outpatient visit to SATUSEHAT, the national health data platform
of the Ministry of Health, when the facility turns it on. This page is for the facility's IT
administrator.

## Before you start

1. Register the facility on the SATUSEHAT platform and get the Organization ID, client ID and client
   secret for the development (sandbox) environment first, then for production.
2. Register each polyclinic and emergency unit as a Location in SATUSEHAT and note its Location ID.
3. Fill in the NIK of every doctor in **Pegawai**. Patients need a NIK too; SATUSEHAT does not take
   patients without one.
4. Take the two base URLs (authentication and FHIR) of the environment from the SATUSEHAT
   documentation. Rosela does not hard-code them.

## Settings

Open **Administrasi > SATUSEHAT**, fill in the connection, save, and press **Uji koneksi**: it asks
SATUSEHAT for an access token with what you saved. Then fill in the Location ID of each polyclinic and emergency unit.
Tick **Kirim kunjungan yang selesai ke SATUSEHAT** when you are ready.

The client secret is stored encrypted with the installation's data key (`ROSELA__SECURITY__DATA_KEY`). If you
restore a backup on an installation with another data key, enter the secret again.

## What is sent

When a doctor finishes an examination, the visit is queued in the same database transaction. The
worker (`rosela-api worker`) then:

1. finds the patient and the doctor in SATUSEHAT by NIK, the first time, and keeps their SATUSEHAT
   ids on the patient and employee records;
2. posts one FHIR R4 transaction bundle: Encounter, Condition for each diagnosis (ICD-10), an
   Observation for each vital sign measured at triage (LOINC codes, UCUM units), Procedure for each
   procedure (ICD-9-CM) and, for drugs with a KFA code in **Daftar obat**, Medication and
   MedicationRequest;
3. keeps the ids SATUSEHAT returns.

Each visit is sent once. A diagnosis or procedure corrected after the visit was sent is not sent
again.

Laboratory results follow the visit. When the laboratory validates an order, it is put on a list;
once the visit's Encounter is in SATUSEHAT, the worker posts ServiceRequest,
Specimen (SNOMED CT type), one Observation per test (LOINC when the test has a code, UCUM unit,
interpretation and reference range) and DiagnosticReport, all pointing to that Encounter. Until then it
waits, however long the stay lasts. A corrected result sends the order again with
status `corrected`. Fill in LOINC codes on the laboratory test list for coded results.

Radiology reports follow the same path: once the radiologist reports an order, the worker posts
ServiceRequest, one Observation with the findings and DiagnosticReport (category RAD) with the
impression as its conclusion. An addendum sends the order again with status `corrected`.

Reports of anatomical pathology and microbiology go the same way once released, with their words as
Observations (categories SP and MB). The specimen is sent without a coded type, because it is
written freely on the order.

Emergency visits are sent when the doctor records the disposition, as an Encounter of
class `EMER` with `hospitalization.dischargeDisposition` (HL7 codes: `home`, `other-hcf` for a
referral, `aadvice` for discharge against advice, `exp` for a death, `oth` for an admission). A
patient registered without identity is skipped until a NIK is filled in; a patient who left before
being seen is not sent.

### More than the visit

Tick **Kirim juga data lanjutan** to send more of the record. It is off until someone turns it on,
because the words of the doctor's note go along. Each of these is a transaction bundle of its own
that points to the Encounter, so a refusal of one holds back nothing else:

| What                    | Resource                         | When it is sent                                                                        |
| ----------------------- | -------------------------------- | -------------------------------------------------------------------------------------- |
| Allergies               | AllergyIntolerance               | recorded during the visit, with a kind chosen                                          |
| Assessment              | ClinicalImpression               | the doctor's last note has a prognosis, which SATUSEHAT requires                       |
| Plan                    | CarePlan                         | the doctor's last note has a plan                                                      |
| Who pays                | Coverage                         | always; a JKN visit needs its SEP for the card number                                  |
| Summary                 | Composition                      | the visit has a signed note of a doctor                                                |
| Medicines handed over   | Medication and MedicationDispense | the pharmacy hands over drugs with a KFA code                                          |
| Immunisations           | Immunization                     | given here on the day of a visit; the vaccine needs a KFA code in **Padanan vaksin dan diet** |
| Review of a prescription | QuestionnaireResponse            | the pharmacy hands over the drugs of a reviewed prescription                           |
| Medicines taken         | Medication and MedicationStatement | handed over to an outpatient, or given during a stay, with a KFA code                 |
| Diets of an inpatient   | NutritionOrder                   | the diet has a counterpart in **Padanan vaksin dan diet**                              |

A MedicationDispense names the MedicationRequest sent with the visit when the prescription did not
change since. The pharmacist is named when their SATUSEHAT id is known, else the organization.

The review of a prescription goes with link ids of our own and no questionnaire, because the public
documentation names none for it.

Not sent yet: medicines a patient brought from home, which are written freely, and signed documents.
A tariff can carry its KPTL code (page **Tarif**); it is in the reports and not sent, because the public
documentation does not say which resource takes it.

## When something goes wrong

The page lists today's visits, and what followed them, with their status. A problem a person must fix says what to do, for
example a polyclinic without a Location ID or a NIK SATUSEHAT does not know; fix it and press
**Kirim ulang**. When SATUSEHAT cannot be reached, the worker tries again by itself with growing
pauses, up to 12 times; `roselactl outbox --retry-dead` requeues what was given up.

## Before production

The bundle follows the SATUSEHAT outpatient guide, but has been tested only against a mock server.
Send a few visits with fictional patients in the development environment and check them in the
SATUSEHAT dashboard before you switch a facility to production.
