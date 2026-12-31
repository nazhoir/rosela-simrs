# Quality and safety

Incidents, accidents at work, infection control audits, surveillance of hospital infections, and
water and waste are recorded with the same engine as the [clinical forms](clinical-forms.md). Their
definitions have `"scope": "facility"`: a record belongs to a day and mostly to a unit, not to a
visit.

| Category | Forms |
| --- | --- |
| `incident` | Patient safety incident (graded by impact and probability, Permenkes 11/2017), accident at work |
| `audit` | Hand hygiene and its facilities, PPE and its facilities, sharps, waste, linen, sterilization, blood components, patient placement, mortuary, bundles (IADP, IDO, ISK, PLABSI, VAP), patient safety goals |
| `surveillance` | Daily counts per unit (device days and infections), one infection of one patient |
| `sanitation` | Waste water quality, liquid and solid waste, groundwater and mains water, pest control |
| `construction` | Before, during and after building work: PCRA, ICRA, rounds and closing checks |

## Records

- Everyone who works in the facility may record (`quality.record.create`) and sees their own
  records. Reading everything takes `quality.record.read`, following up, closing and voiding
  `quality.record.manage`. The role `quality_officer` has all three.
- An incident is `open` until the quality team closes it with a note. Other records are `closed`
  from the start.
- The database refuses to change a record. One entered in error is voided, by its author within
  2 x 24 hours or by the quality team at any time, and entered again.
- Creating, opening, following up, closing and voiding are in the audit trail.

## Building work

_Proyek bangunan_ lists the projects. Every record of the category `construction` belongs to one.

1. **PCRA** weighs nine hazards of the work, from dust to blocked escape routes, and lists the permits it needs.
2. **ICRA** gives the class of precautions (I to IV) from the kind of activity and the risk group of the area, by the matrix of Permenkes 27/2017. Where the matrix leaves a choice between III and IV, so does the form: the infection control committee decides.
3. **Rounds** check whether the rules are kept. A project says how many days may pass between two rounds; while it runs the page shows when the next is due and which are late. Nobody is sent a reminder.
4. **Closing checks** say whether the area may be used again.

The page shows the compliance of each project and, averaged over projects, of each contractor. What was found per criterion is under _Rekap dan laju_.

## Counts and rates

`GET /facilities/{id}/quality/summary` counts the records of one form per day, month or year, split
by unit, result or the answers to a question, with the sum of every number. A form may define
`measures`:

```json
{ "id": "vap_rate", "label": "Laju VAP", "count": ["vap"], "of": ["ventilator_days"], "per": 1000 }
```

The rate is the sum of `count` over the sum of `of`, times `per`. A yes counts one, a no counts only
in `of`, and "does not apply" in neither. With nothing to count over there is no rate, which is not
the same as a rate of zero.

A question with several answers counts a record under each of them, so its rows can add up to more
than the total.

## Not there yet

Sending incidents to the national reporting system (SP2KP, KNKP) and the investigation forms (RCA).
