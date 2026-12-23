# Licensing

| Part | Licence | Reason |
| --- | --- | --- |
| `apps/*` | AGPL-3.0-or-later | Anyone who changes them and runs them as a service must publish their changes |
| Core crates (`api`, `app`, `domain`, `db`, `auth`, `audit`, `worker`, `terminology`, `telemetry`, `migrate-khanza`, `cli`) | AGPL-3.0-or-later | Clinical logic, security and the migration tool stay open |
| `packages/ui`, `forms`, `i18n`, `tokens`, `config` | AGPL-3.0-or-later | Part of the application's interface |
| `crates/integrations` | Apache-2.0 | The SATUSEHAT/BPJS integrations are useful to every SIMRS |
| `crates/payments-core` and the `payments-*` adapters | Apache-2.0 | Banks and payment providers can easily add adapters |
| `packages/api-client` | Apache-2.0 | Others may build applications that call the Rosela API |
| `docs/` | AGPL-3.0-or-later | May be split out to CC BY 4.0 later |

In practice:

- The root `LICENSE` holds AGPL-3.0; Apache-2.0 folders have their own `LICENSE`.
- Every `Cargo.toml` and `package.json` sets `license` to an SPDX expression, and every source file
  carries an `SPDX-License-Identifier` header.
- Apache-2.0 packages must not depend on AGPL packages. `scripts/check-licenses.ts` checks the Rust
  and TypeScript dependency graphs in CI. `cargo deny` checks third-party licences.
- Terminology data (ICD, LOINC, KFA) has terms of use set by its publishers; the files are not in
  the repository. See [terminology-data.md](terminology-data.md).
- Contributions use the DCO, with no CLA. Contributors' code therefore cannot be relicensed without
  each contributor's permission. A managed service can still be sold, because the AGPL allows it.
