#!/bin/sh
# SPDX-License-Identifier: AGPL-3.0-or-later
# Starts PostgreSQL with WAL archiving to the pgBackRest repository. Without
# ROSELA_BACKUP_PASSPHRASE archiving stays off (and the backup service
# refuses to start), so a missing secret is noticed instead of silently
# filling the disk with unusable WAL.
set -eu

# The image's own ENTRYPOINT clears the base image's CMD, but a Compose
# `command: postgres ...` would still arrive here; keep only the options.
if [ "${1:-}" = postgres ]; then
	shift
fi

if [ -n "${ROSELA_BACKUP_PASSPHRASE:-}" ]; then
	rosela-pgbackrest write-config
	set -- -c wal_level=replica \
		-c archive_mode=on \
		-c "archive_command=rosela-pgbackrest archive-push %p" \
		-c "archive_timeout=${ROSELA_BACKUP_ARCHIVE_TIMEOUT:-300}" \
		-c max_wal_senders=3 \
		"$@"
fi
exec docker-entrypoint.sh postgres "$@"
