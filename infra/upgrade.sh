#!/bin/sh
# SPDX-License-Identifier: AGPL-3.0-or-later
# Upgrades a Compose installation to the release in ROSELA_VERSION (infra/.env):
#   1. fetches the new images,
#   2. takes a differential backup and stops if it fails,
#   3. checks the database and the audit log and applies migrations
#      (roselactl upgrade, recorded in the audit log),
#   4. restarts every service on the new images.
# If anything goes wrong after step 2, infra/restore.sh brings the database
# back to the backup.
set -eu
cd "$(dirname "$0")"
compose="docker compose -f compose.yaml --env-file .env"

if [ "${1:-}" = "--build" ]; then
	$compose build
else
	$compose pull
fi
echo "Taking a backup before the upgrade..."
$compose exec -T backup rosela-pgbackrest backup --type=diff
$compose run --rm --entrypoint roselactl migrate upgrade --dry-run
$compose stop api worker
$compose run --rm --entrypoint roselactl migrate upgrade
$compose up -d
# The Caddyfile is a mounted file: a new one is only read after a restart.
$compose restart caddy
echo "Upgrade finished."
