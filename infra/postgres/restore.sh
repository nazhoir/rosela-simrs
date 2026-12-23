#!/bin/sh
# SPDX-License-Identifier: AGPL-3.0-or-later
# Restores the database from the pgBackRest repository into the (stopped)
# data directory. Without arguments it restores to the end of the archived
# WAL; `--target "2026-12-24 09:30:00+07"` restores to a point in time.
# Run only through infra/restore.sh, which stops the database first.
set -eu

if [ -f "${PGDATA:-/var/lib/postgresql/data}/postmaster.pid" ]; then
	echo "PostgreSQL is still running on this data directory; stop it first." >&2
	exit 1
fi
if [ "${1:-}" = "--target" ]; then
	[ -n "${2:-}" ] || { echo "--target needs a time" >&2; exit 2; }
	exec rosela-pgbackrest restore --delta --type=time --target="$2" --target-action=promote
fi
exec rosela-pgbackrest restore --delta
