#!/bin/sh
# SPDX-License-Identifier: AGPL-3.0-or-later
# Installed as /usr/local/sbin/rosela-restore. Restores the database from the
# pgBackRest backups on a server without Docker:
#   sudo rosela-restore                                   # latest state
#   sudo rosela-restore --target "2026-12-24 09:30:00+07"   # point in time
# Stops Caddy, Rosela, the backup timer and PostgreSQL, restores over the
# data directory, starts everything again and checks the audit log.
set -eu
. /opt/rosela/lib/rosela-native.sh
require_root

target=""
if [ "${1:-}" = "--target" ]; then
	target="${2:?--target needs a time}"
elif [ -n "${1:-}" ]; then
	die "unknown option $1"
fi

printf 'This replaces the current database with the backup. Type RESTORE to go on: '
read -r answer
[ "$answer" = "RESTORE" ] || { echo "Stopped; nothing changed."; exit 1; }

data_dir="$(sed -n 's/^pg1-path=//p' "$PGBACKREST_CONF")"
[ -n "$data_dir" ] || die "no pg1-path in $PGBACKREST_CONF"
systemctl stop caddy rosela.target rosela-backup.timer
systemctl stop postgresql
[ ! -f "$data_dir/postmaster.pid" ] || die "PostgreSQL is still running on $data_dir"
if [ -n "$target" ]; then
	pgbr restore --delta --type=time --target="$target" --target-action=promote
else
	pgbr restore --delta
fi
systemctl start postgresql
wait_for_postgres
systemctl start rosela.target rosela-backup.timer caddy
ctl audit-verify
echo "Restore finished. Check the data, then take a new full backup:"
echo "  sudo runuser -u postgres -- /opt/rosela/bin/rosela-backup full"
