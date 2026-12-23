# ADR 0005: Multiple facilities from phase 0

Status: accepted (23 Dec 2026)

One installation can serve several hospitals or clinics. All facility-owned data carries
`facility_id`, roles are granted per facility, and every permission check names its facility.
The UI shows an active facility picker from the start.
