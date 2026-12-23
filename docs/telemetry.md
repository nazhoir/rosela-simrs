# Registry and statistics

Each facility decides for itself. Every option is off until an admin ticks it, and nothing is sent
before that. Rosela uses no licence key and no mandatory activation.

| Option | What is sent | When |
| --- | --- | --- |
| Update check | Version, operating system, random installation ID | Once a day |
| Register the facility | Name, type, regency/city, province, contact email if given | When registered and when it changes |
| Show in the public list | Permission to show the name and city | Separate from registration |
| Basic statistics | Version, active modules, number of facilities, active user range, visits per month, beds | Once a month |

Never sent: patient data, NIK numbers, employee names, diagnoses, procedures, prescriptions, bills,
users' IP addresses, audit log contents.

- The payload types live in `crates/telemetry` with `deny_unknown_fields`, and the
  `payload_fields_are_reviewed` test fails when a new field has not been reviewed.
- `ROSELA_TELEMETRY=off` turns off every submission whatever the UI options say.
- The installation ID is created when the first facility opts in and deleted when every option is
  turned off.
- Every change to the options is recorded in the audit log.

Phase 0 stores the options and shows a preview. Submissions and the `apps/registry` service come in
phase 1.
