#!/bin/sh
# SPDX-License-Identifier: AGPL-3.0-or-later
# The backup service: creates the pgBackRest stanza, checks that WAL
# archiving works, then takes a full backup every Sunday and a differential
# backup on the other days at ROSELA_BACKUP_HOUR (server local time, TZ).
# A backup also runs right away when none exists yet.
set -eu

hour="${ROSELA_BACKUP_HOUR:-1}"
until pg_isready -q -h "${ROSELA_PG_SOCKET:-/var/run/postgresql}" -U "${POSTGRES_USER:-rosela}"; do
	sleep 5
done
rosela-pgbackrest stanza-create
rosela-pgbackrest check

backup() {
	type="$1"
	echo "rosela-backup: starting $type backup at $(date -Iseconds)"
	if rosela-pgbackrest backup --type="$type"; then
		date -Iseconds >/var/lib/pgbackrest/last-success
		echo "rosela-backup: $type backup finished at $(date -Iseconds)"
	else
		echo "rosela-backup: $type backup FAILED at $(date -Iseconds)" >&2
	fi
}

if ! rosela-pgbackrest info --output=json | grep -q '"label"'; then
	backup full
fi

last=""
while true; do
	today="$(date +%F)"
	if [ "$(date +%-H)" -eq "$hour" ] && [ "$last" != "$today" ]; then
		if [ "$(date +%u)" -eq 7 ]; then backup full; else backup diff; fi
		last="$today"
	fi
	sleep 300
done
