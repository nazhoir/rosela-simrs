# apps/registry (phase 1)

The project's own registry service (Axum + a small PostgreSQL) that receives opt-in submissions
from Rosela installations: update checks, facility registration and basic statistics. It is not
installed at hospitals, does not store the sender's IP address, and deletes installations that
have been silent for 12 months.

Phase 0 only prepares the installation side (the `rosela-telemetry` crate, the
`ROSELA_TELEMETRY=off` switch, the wizard step and the Settings menu). Licence: AGPL-3.0-or-later.
