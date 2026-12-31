# Letters and car park

Schema `office`. Neither has anything to do with patients.

## Letters

Page _Arsip surat_ (`/letters`).

- Incoming and outgoing letters get a register number of their own (`SM`, `SK`) beside the number on the
  letter.
- Classification, room, cabinet, shelf and folder are typed. What was typed before is offered again, so there
  are no lists to keep up first.
- A letter can have a day by which it must be answered. It counts as owed until the answer is chosen from the
  archive or a day is filled in, and the page can show only those, whatever year they are from.
- One scan per letter (PDF or picture, up to 10 MB) is kept in the database, like the documents of patients.
  Opening it is written to the audit trail.
- `office.letter.read` does not see letters marked confidential, nor the words used on them.
  `office.letter.manage` sees and edits all.
- A letter that is removed stays in the database with the reason.

Letters about patients are [clinical forms](clinical-forms.md), not letters of this archive.

## Car park

Page _Parkir_ (`/parking`).

- A rate is per hour or per day of 24 hours. Every one that began counts, and at least one. The rate is copied
  when the vehicle comes in, so a change does not touch vehicles inside.
- Cards are optional. Their number and what their barcode says can differ; a scanner that types and presses
  Enter works on the page. Neither a card nor a vehicle can be inside twice.
- A vehicle is let out by ticket, card or plate. The fee is worked out again at that moment.
- The money is not journalised per vehicle. Enter what was handed in once a day in the cash book, or what the
  operator pays when the car park is let. The report data _Parkir_ gives the totals.
