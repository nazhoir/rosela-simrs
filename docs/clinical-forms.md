# Clinical forms

Screenings (and later assessments and other forms) are described as data and filled, scored,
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
