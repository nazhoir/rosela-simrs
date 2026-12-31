# Reports

There are two kinds:

- **Laporan RS**: the fixed forms of the ministry (RL 3.1, 4a, 4b, 5), see [phase 3](phase-3.md).
- **Susun laporan** (`/reports/pivot`): records counted by whatever the user picks, with 184
  ready-made reports to start from. This page is about these.

## How a report is made

A dataset is a kind of record (visits, diagnoses, drugs handed out). A report takes one dataset, a
period, up to eight dimensions for the rows, one across, up to eight measures, and filters.

| Dataset | A record is |
| --- | --- |
| `visits` | a visit, with waiting and examination times and the emergency arrival |
| `admissions`, `discharges` | an inpatient stay, by the day it began or ended |
| `diagnoses` | a diagnosis of a visit, by code, chapter, group or watched disease |
| `procedures`, `surgeries` | a procedure or operation, with the safety checklist |
| `laboratory`, `radiology` | a test or exam, with the time until its result |
| `notes`, `vitals` | a signed progress note, a set of vital signs |
| `appointments`, `referrals`, `consultations` | what is described in [around a visit](visit-planning.md) |
| `births`, `deaths`, `immunizations` | the registers of [births, deaths and immunisations](life-events.md) |
| `lab_studies` | specimens for pathology and microbiology, with the time from the order to the report |
| `form_answers` | an option chosen in a signed clinical form |
| `drugs` | a line of a prescription handed out, with what it cost |
| `stock`, `purchases` | a stock movement, a line of a receipt |
| `income`, `payments` | a line of an invoice that is not void, a payment |
| `supplies`, `supply_documents` | a movement of supplies, a line of a request, order or other document |
| `assets`, `asset_work` | a piece of equipment, a job on one |
| `meals` | a meal of an inpatient |

Datasets, dimensions and measures are constants in `crates/db/src/repo/pivot.rs`. A request names
them and gives values, which are bound; no SQL is made from what a user types. The database works
out the totals too (`GROUPING SETS`), so a patient with two visits counts once in the total of
patients, and an average over all is not a sum of averages.

To add a ready-made report, add it to `apps/web/src/lib/report-presets.json`. The test
`the_ready_made_reports_work` runs every one of them. To add a dimension or measure, add it in
`pivot.rs` and its name in `packages/i18n` (`pivot.dimension.*`, `pivot.measure.*`); the test
`every_dimension_and_measure_can_be_counted` picks it up.

## Who sees what

| Needs | Datasets |
| --- | --- |
| `report.statistics.read` | everything but money, supplies and equipment |
| `pharmacy.stock.read` | `drugs`, `stock`, `purchases` |
| `supply.stock.read` | `supplies`, `supply_documents` |
| `asset.asset.read` | `assets`, `asset_work` |
| `finance.report.read` | `income`, `payments`, and what drugs cost |

Patients are only named, and the words of a note only shown, to those who may read patients and, for
clinical datasets, medical records. Datasets about money have no disability or diagnosis.
Opening such a report is in the audit trail (`report.patients.read`).

## Reports from clinical forms

`form_answers` counts every option of every form, by the title of the form, the question and the
answer as the form had them when it was signed. A register that is only counted by its answers, like
the one of tuberculosis cases, needs a form and presets, and no table of its own. A corrected or
voided form no longer counts.

## Good to know

- Days are the facility's calendar days. A visit counts on its visit date, an invoice on the day it
  was paid, or made when it is still open.
- _Golongan penyakit_ follows the cause groups of the
  [WHO Global Health Estimates](https://cdn.who.int/media/docs/default-source/gho-documents/global-health-estimates/ghe2021_cod_methods.pdf). _Penyakit dalam
  pengamatan_ lists diseases that are watched or reported, by ICD-10 code. A diagnosis is a signal,
  not a confirmed case: the epidemiologist still checks it against the case definition.
- What a drug cost is the average purchase price of the batches it came from. Drugs from stock
  without a receipt (an opening count) have no cost and are left out of the margin.
- One report may take the database 30 seconds and give 50,000 groups.
