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

## Records

- Everyone who works in the facility may record (`quality.record.create`) and sees their own
  records. Reading everything takes `quality.record.read`, following up, closing and voiding
  `quality.record.manage`. The role `quality_officer` has all three.
- An incident is `open` until the quality team closes it with a note. Other records are `closed`
  from the start.
- The database refuses to change a record. One entered in error is voided, by its author within
  2 x 24 hours or by the quality team at any time, and entered again.
- Creating, opening, following up, closing and voiding are in the audit trail.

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
