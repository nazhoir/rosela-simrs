## Summary

What changed and why.

## How to test

- [ ] `just check` passes on my machine

## Checklist

- [ ] Every commit has a `Signed-off-by` line (`git commit -s`), see CONTRIBUTING.md
- [ ] If the API contract changed: `just gen-api` has been run
- [ ] If SQL queries changed: `just sqlx-prepare` has been run
- [ ] Text that users read is in Indonesian and lives in `packages/i18n`; code, comments, errors and docs are in English
