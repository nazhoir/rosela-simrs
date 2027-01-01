# Clinical forms

Screenings, assessments, observations, examination results, check lists, criteria and care notes are described as data and filled, scored,
stored, read and printed by one engine. A new form is a new JSON file, not a new table and page.

## Where things are

| Part | Place |
| --- | --- |
| Definitions | `crates/clinical-forms/forms/<category>/<code>.json`, listed in `src/catalogue.rs` |
| Scoring and checks | `crates/clinical-forms/src/evaluate.rs`, the same code for live scoring and for saving |
| Records | `emr.form_record`, with the exact definition each was filled with in `emr.form_definition` |
| Rules | `crates/app/src/usecase/forms.rs` |
| Web | `apps/web/src/routes/(app)/forms`, `apps/web/src/lib/components/clinical-form-*.svelte` |

## A definition

- `sections` hold the questions (`yes_no`, `choice`, `multi`, `number`, `text`, `long_text`,
  `date`, `calculated`). `show_if` asks a question only when it applies; `vital` fills a number
  from the vital signs of the visit.
- `scores` add up the points of options, of `points` rules and of `extra` rules (age, sex), or
  `sum` numbers. `bands` say what a score means.
- `conclusions` are rules tried in order; the first that holds is the conclusion. Without one the
  band of the first score is. `alerts` are shown whenever they hold, also while a form is
  incomplete (thoughts of suicide, a critical glucose).
- `series` marks a form that is filled again and again during a visit, such as an early warning
  score. The visit shows its records as one table over time; items with `daily_total` are added up
  for each day.
- `phrases` names a list that the facility keeps itself (**Template klinis** in the menu): nursing
  problems with their plans, and text templates. Rosela ships these lists empty, because published
  standards such as SDKI need a licence of their owner.
- `sources` cite where the questions, points and cut-offs come from. A form without a source does
  not pass the tests.
- `licensed` marks an instrument whose wording belongs to someone else. Such a form has no
  questions of the instrument; the facility fills its own licensed sheet and records the scores.

The text of a form is Indonesian, because the people who fill it read it. Several instruments
were translated for Rosela from the published English version (FTND, WAST, FRAIL, AMT, PUMA,
STRONGkids, MST, SRQ-20). They are not validated translations: let the clinical staff of the
facility review the wording before use.

`crates/clinical-forms/tests` checks that every file is well formed (identifiers, references,
bands without gaps, a conclusion for every case) and each form's scores at both sides of every
published cut-off.

## What there is

| Category | Forms |
| --- | --- |
| `screening` | 36 screenings |
| `assessment` | Medical assessment for each speciality, nursing assessment for each kind of care, risk of falls, pressure injury and suicide, pain, function, special needs, physiotherapy, speech therapy, need for social aid |
| `monitoring` | NEWS2, PEWS, MEOWS and WHO danger signs of the newborn; observation sheets, fluid balance, glucose, transfusion, nursing notes |
| `examination` | ECG, echocardiography, treadmill, spirometry, ultrasound, slit lamp, OCT, ENT endoscopy |
| `perioperative` | Before, during and after surgery and anaesthesia, recovery scores, TOLAC, Bishop score, procedure reports |
| `criteria` | Entry to and discharge from ICU, HCU, PICU, NICU and isolation; fibrinolysis check list |
| `consent` | General, inpatient and procedure consent, refusal of advice, discharge against advice, privacy, second opinion, no resuscitation and others, 18 in all |
| `letter` | Sick leave, health, pregnancy, drug and TB test, fit to fly, referral, birth, death and others, 17 in all |
| `incident`, `audit`, `surveillance`, `sanitation`, `construction` | Records about the facility, 35 in all: see [quality and safety](quality.md) |
| `care` | Education, case management, discharge planning, hand-over, delivery note, pharmacy counselling, registers of tuberculosis and Covid-19 cases, care of Covid-19 patients, haemodialysis, rehabilitation |

The entry and discharge criteria are a starting point: each hospital sets its own. The scores of
Morse, Humpty Dumpty, Edmonson, Braden and MoCA-INA are recorded without the wording of the
instruments (`licensed`). The absconding risk form is not a validated scale and says so.

A form without a score or rule has no conclusion; its most serious alert then stands in the lists.
`observed_at` says when an observation was made, which may be before it was entered, but not before
the visit nor in the future.

## Covid-19

Claims for Covid-19 to the Ministry of Health ended on 31 August 2023, but the disease is still
watched: circular SR.03.01/C/1422/2025 of 23 May 2025 asks facilities to report specimen results
through All Record Tc-19, and cases of ILI, SARI, pneumonia and Covid-19 through SKDR.

- `covid19` classifies a patient by the case definitions of the WHO of 22 July 2022. Travel and
  visits to health facilities are recorded but decide nothing.
- `covid19_case` is the case register, filled again when something changes. **Susun laporan** has
  counts by status, outcome, age and severity.
- `covid19_treatment` keeps the days in each kind of room, the guarantee and claim numbers and
  what was done with the body.

Nothing is sent from Rosela yet. The RS Online guide of 27 January 2026 still asks for the data of
patients with Covid-19, but leaves its list of variables out, and no public description of an
interface to All Record Tc-19 or SKDR was found. Staff enter the data there and write the day in
the case register.

## Letters and consents

A form with a `letter` reads and prints as a text. `{places}` in a paragraph are filled with
answers (`{days}`) and with facts (`{patient.name}`, see `FACTS` in `src/letter.rs`). A paragraph
whose answers are all open is left out, and so is one whose `when` does not hold.

- `number_code` gives the letter a number when it is signed: `0012/SKS/XII/2026`. The series starts
  again each year for each facility and code. A correction keeps the number.
- `signers` lists who signs besides the author. Their names are required at signing, the drawn
  signature is not: without it the printed paper is signed by hand. A drawn signature is a picture
  of a signature, not a certified electronic signature (UU ITE, PP 71/2019).
- `emr.consent.record` lets the front office fill and read consents and administrative letters
  without access to the rest of the medical record.
- The letterhead comes from the facility's name, address and contact, which a system admin sets on
  the home page.

The texts are written for Rosela. Let the facility's legal and medical staff read them before use.

## Records

The rules follow the progress notes. A draft belongs to its author and nobody else sees it. A
signed form does not change, which the database enforces too; its author corrects it with a new
one, or marks it as entered in error, within 2 x 24 hours. Nothing is deleted. Signing,
correcting, voiding, reading, a patient's history and the register are in the audit trail.

Permissions: `emr.form.record` to fill (doctors, nurses, nutritionists, pharmacists),
`emr.record.read` to read. A form with `"author": "doctor"` also takes `emr.diagnosis.write`.

## Not done yet

- Results are not sent to SATUSEHAT (as QuestionnaireResponse or Observation).
- Forms are not in the mobile app or the patient portal.
