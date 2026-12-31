# Pathology and microbiology

Anatomical pathology and microbiology examine one specimen and answer with a
written report, not with a list of numbers. Each specimen is a **study** with
its own number (`PA-2026-000001`, `MB-2026-000001`).

| State | What happened | Who |
| --- | --- | --- |
| `ordered` | The doctor sent a specimen from the examination page | `lab.order.create` |
| `received` | The laboratory has it, with a note on its state | `lab.result.write` |
| `reported` | A report was released | `lab.result.validate` |
| `cancelled` | Cancelled with a reason before any report | the doctor who ordered, or the laboratory |

## Reports

- Laboratory staff save drafts. Only staff who write or validate results see
  a draft; everyone who may read orders sees the released report.
- A pathology report needs a macroscopic and a microscopic description and a
  conclusion before release.
- A microbiology report has the growth and, when something grew, the
  organisms with their susceptibility (S, I, R), MIC and zone. `pending`
  growth releases a preliminary report, for example the Gram stain of a blood
  culture. The final report then goes out as a correction.
- A released report cannot change. A correction is a new report with a
  reason; the earlier one stays readable below it. A database trigger
  enforces this.

The laboratory enters the susceptibility category itself, by the breakpoint
standard it uses. Rosela does not derive S, I or R from an MIC or a zone.

## Antibiogram

The antibiogram counts the first isolate of each organism per patient in the
period, so that a patient cultured many times does not weigh more than others.
Percentages from fewer than 30 isolates are marked. Both rules follow CLSI
M39, *Analysis and Presentation of Cumulative Antimicrobial Susceptibility
Test Data*. Organism names are compared without regard to case; names used
before are offered while typing.

## Billing

An examination may have a tariff. A study that is not cancelled is charged
once, as a laboratory line of the visit.
