# Phase 3: inpatient care and hospital management

Phase 3 serves hospitals with wards: inpatient stays and their beds with the BPJS bed
availability service (Aplicares), the operating theatre and nutrition; on the management side
INA-CBG claims, hospital reports, finance and bank payments (QRIS, virtual accounts,
host-to-host); and for people outside the hospital's own staff work, human resources and
attendance, a patient portal, Rosela as a single sign-on provider (OpenID Connect) for the
hospital's other applications, and a FHIR interface for outside parties.

The work lands as stacked pull requests on top of phase 2, merged in order.

## Done

| Part | Contents |
| --- | --- |
| Inpatient care | Wards are units of kind Rawat inap. Each ward has rooms of one care class (VVIP, VIP, class 1 to 3, ICU, ICCU, NICU, PICU, HCU, isolation), for men, women or both, and the rooms have beds. A bed is free, occupied, being cleaned or out of use; it is occupied only by a stay, and a bed that a patient left is cleaned before it is free again. An admission comes from the emergency department (patients whose disposition was "admitted" wait on a list until they get a bed), from an outpatient visit or directly, with the attending doctor (DPJP), the payer, the class a BPJS participant is entitled to and the working diagnosis; a patient has one stay at a time and a room for the other sex is refused. The stay is a visit to the ward that stays open until the discharge, so CPPT notes, diagnoses, procedures, laboratory and radiology orders use the usual medical record; prescriptions go to the pharmacy one after another, each sent when the doctor chooses. The patient moves to another bed, in the same ward or another, with a reason, and the care class follows the room; the attending doctor can be handed over. The discharge needs a primary diagnosis and the discharge summary (resume medis: how the patient left, their condition, the course of the stay, instructions and follow-up; a death needs its time, a referral the receiving facility); the bed is left to be cleaned, the last draft prescription goes to the pharmacy and the stay is sent to SATUSEHAT as an Encounter of class IMP with its discharge disposition. The cashier bills a stay on the day of discharge: the ward's admission fee (its registration tariff), each bed at the daily tariff of its class for the nights spent in it (at least one day per stay) and the ward's consultation tariff for each day a doctor signed a note (visite), per doctor, with the usual procedures, drugs, laboratory and radiology. New permissions: wards and tariffs, admissions and bed status, discharges. Web: Rawat inap (bed board by room, patients waiting from the emergency department, admission, census with recent discharges, transfer, DPJP, discharge, printable discharge summary) and Kamar dan tempat tidur (rooms, beds, class tariffs); on the examination page an inpatient sends prescriptions to the pharmacy and sees the earlier ones |
| Bed availability (Aplicares) | Every room of the wards is registered at BPJS Aplicares with its class code, capacity and free beds (split by the sex the room takes) and updated through the outbox whenever one of its beds changes; a room out of use is deleted there and a room whose class changed is moved. The facility sets the Aplicares address, an optional user key and the BPJS class code of each care class; the BPJS page lists every room with what BPJS was last told and its refusal, and sends every room again on request. Free beds per care class appear on the Rawat inap page and at the bottom of the lobby queue display, counts only. Checked only against a mock gateway (see [BPJS](bpjs.md)) |

## Not done yet

- Inpatient: nursing care plans and the medication administration record (MAR); inpatient
  prescriptions are dispensed from the outpatient depot; a deposit (uang muka) before admission;
  charges for upgrading a BPJS participant above their entitled class.
