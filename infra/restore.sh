#!/bin/sh
# SPDX-License-Identifier: AGPL-3.0-or-later
# Restores the Rosela database from the pgBackRest backups.
#   infra/restore.sh                                  # latest state
#   infra/restore.sh --target "2026-12-24 09:30:00+07"  # point in time
# Stops the API, worker, backup service and database, restores over the
# data directory, starts everything again and checks the audit log.
set -eu
cd "$(dirname "$0")"
compose="docker compose -f compose.yaml --env-file .env"

printf 'This replaces the current database with the backup. Type RESTORE to go on: '
read -r answer
[ "$answer" = "RESTORE" ] || { echo "Stopped; nothing changed."; exit 1; }

$compose stop caddy api worker backup postgres
$compose run --rm --no-deps --user postgres --entrypoint rosela-restore postgres "$@"
$compose up -d
$compose run --rm --no-deps --entrypoint roselactl api audit-verify
echo "Restore finished. Check the data, then take a new full backup:"
echo "  $compose exec backup rosela-pgbackrest backup --type=full"
