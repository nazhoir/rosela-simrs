#!/bin/sh
# SPDX-License-Identifier: AGPL-3.0-or-later
# Run by rosela-backup.service (as postgres) from rosela-backup.timer: a full
# backup on Sundays and when none exists yet, a differential one otherwise.
# `rosela-backup full` or `rosela-backup diff` forces the type.
set -eu
conf="${PGBACKREST_CONF:-/etc/pgbackrest/pgbackrest.conf}"
pgbr() { pgbackrest --config="$conf" --stanza=rosela "$@"; }

type="${1:-}"
if [ -z "$type" ]; then
	if ! pgbr info --output=json | grep -q '"label"'; then
		type="full"
	elif [ "$(date +%u)" -eq 7 ]; then
		type="full"
	else
		type="diff"
	fi
fi
echo "rosela-backup: starting $type backup"
pgbr backup --type="$type"
date -Iseconds >/var/lib/pgbackrest/last-success
echo "rosela-backup: $type backup finished"
