#!/bin/sh
# SPDX-License-Identifier: AGPL-3.0-or-later
# The steps of an update of a server without Docker, one verb per call. Run
# as root by rosela-updater (crates/updater); not meant to be run by hand
# (rosela-upgrade is). Every verb can be repeated. The verbs, and the
# "rosela-error:" and "rosela-warning:" lines, are those of compose.sh.
#
#   ROSELA_NEW        infra/ of the new release, next to its dist/
#   ROSELA_PRISTINE   infra/ of the installed release, as released
#   ROSELA_SAVED      where the replaced files are kept
#   ROSELA_TO         the new version
set -eu
. "$ROSELA_NEW/native/lib.sh"

dist="$(dirname "$ROSELA_NEW")/dist/rosela"
caddyfile="${CADDYFILE:-/etc/caddy/Caddyfile}"
units="${SYSTEMD_DIR:-/etc/systemd/system}"
sbin="${ROSELA_SBIN:-/usr/local/sbin}"

fail() {
	code="$1"
	shift
	[ $# -eq 0 ] || echo "$*" >&2
	echo "rosela-error: $code" >&2
	exit 1
}

psql_su() { runuser -u postgres -- psql -X -q -v ON_ERROR_STOP=1 -d "$1" -Atc "$2"; }

wait_for_writes() {
	wait_for_postgres
	i=0
	# A restore replays the log first; it is over when the database accepts writes.
	until [ "$(psql_su rosela 'SELECT pg_is_in_recovery()' 2>/dev/null)" = f ]; do
		i=$((i + 1))
		[ "$i" -lt 1800 ] || fail step_failed "PostgreSQL did not come up"
		sleep 2
	done
}

caddyfile_edited() {
	[ -f "$caddyfile" ] && ! cmp -s "$caddyfile" "$ROSELA_PRISTINE/Caddyfile" &&
		! cmp -s "$caddyfile" "$ROSELA_NEW/Caddyfile"
}

# The environment the Caddyfile reads, from the unit that runs it.
validate_caddyfile() {
	(
		for v in $(systemctl show caddy --property=Environment --value); do export "${v?}"; done
		caddy validate --adapter caddyfile --config "$1"
	)
}

# Caddy lets users in and the worker sends messages out, so neither may run
# before the update is over, not even when the server starts again halfway.
close() {
	for unit in caddy rosela-worker; do
		mkdir -p "$units/$unit.service.d"
		printf '[Unit]\n# An update is running or has to be repaired (docs/updates.md).\nConditionPathExists=/nonexistent\n' \
			>"$units/$unit.service.d/rosela-update.conf"
	done
	systemctl daemon-reload
}
allow() {
	rm -f "$units/$1.service.d/rosela-update.conf"
	systemctl daemon-reload
}

case "${1:?a verb}" in
prepare)
	[ -d "$ROSELA_PREFIX/bin" ] && [ -f "$ROSELA_ETC/rosela.env" ] ||
		fail step_failed "Rosela is not installed in $ROSELA_PREFIX"
	# Built for another C library or processor: say so before anything stops.
	version="$("$dist/bin/roselactl" --version 2>&1)" || fail not_supported "$version"
	[ "$version" = "roselactl $ROSELA_TO" ] || fail bad_release "$version"
	# Going back restores the whole PostgreSQL server, which would also take
	# another application's data back.
	others="$(psql_su postgres "SELECT string_agg(datname, ', ') FROM pg_database
		WHERE NOT datistemplate AND datname NOT IN ('postgres', 'rosela')")"
	[ -z "$others" ] || fail shared_database "$others"
	free="$(df -Pm "$ROSELA_PREFIX" | awk 'NR == 2 { print $4 }')"
	[ "$free" -ge 1024 ] || fail disk_full "$free MB free, 1024 MB needed"
	validate_caddyfile "$ROSELA_NEW/Caddyfile"
	# What an earlier update kept.
	rm -rf "$ROSELA_SAVED"
	if caddyfile_edited; then echo "rosela-warning: caddyfile_kept" >&2; fi
	;;
check)
	# roselactl runs as the rosela user, who cannot look into the agent's folder.
	check="$(mktemp -d "$ROSELA_PREFIX/check.XXXXXX")"
	trap 'rm -rf "$check"' EXIT
	chmod 755 "$check"
	install -m 755 "$dist/bin/roselactl" "$check/roselactl"
	ROSELACTL="$check/roselactl" ctl upgrade --dry-run
	;;
backup)
	runuser -u postgres -- "$ROSELA_PREFIX/bin/rosela-backup" diff
	;;
stop)
	close
	# Caddy first: nobody can start something that would be cut off.
	systemctl stop caddy
	systemctl stop rosela.target rosela-api rosela-worker rosela-web rosela-migrate
	;;
schema)
	psql_su rosela "SELECT count(*) || ':' || coalesce(max(version), 0) FROM public._sqlx_migrations WHERE success"
	;;
mark)
	psql_su rosela "SELECT clock_timestamp()"
	# A restore stops at the first change after this moment.
	sleep 1
	;;
install)
	if [ ! -f "$ROSELA_SAVED/complete" ]; then
		rm -rf "$ROSELA_SAVED"
		mkdir -p "$ROSELA_SAVED/prefix" "$ROSELA_SAVED/units" "$ROSELA_SAVED/sbin"
		for f in bin web lib REVISION VERSION; do
			[ ! -e "$ROSELA_PREFIX/$f" ] || cp -a "$ROSELA_PREFIX/$f" "$ROSELA_SAVED/prefix/"
		done
		for f in "$units"/rosela*; do [ ! -f "$f" ] || cp -a "$f" "$ROSELA_SAVED/units/"; done
		for f in roselactl rosela-restore rosela-upgrade; do
			[ ! -f "$sbin/$f" ] || cp -a "$sbin/$f" "$ROSELA_SAVED/sbin/"
		done
		[ ! -f "$caddyfile" ] || cp -a "$caddyfile" "$ROSELA_SAVED/Caddyfile"
		sync
		touch "$ROSELA_SAVED/complete"
	fi
	"$ROSELA_NEW/native/install.sh" --dist "$dist" --files-only
	if caddyfile_edited; then
		install -m 644 "$ROSELA_NEW/Caddyfile" "$caddyfile.new"
		echo "rosela-warning: caddyfile_kept" >&2
	else
		install -m 644 "$ROSELA_NEW/Caddyfile" "$caddyfile"
	fi
	sync
	;;
migrate)
	wait_for_postgres
	ctl upgrade
	;;
start-core)
	# Restart: after a power cut the system may have started the old ones.
	systemctl restart rosela-api rosela-web
	;;
before-open)
	validate_caddyfile "$caddyfile"
	;;
open)
	allow caddy
	systemctl start caddy
	;;
background)
	allow rosela-worker
	systemctl start rosela.target rosela-worker
	# The agent itself is replaced too; this update runs in its own unit.
	systemctl try-restart --no-block rosela-updater.service
	;;
restore-files)
	# Nothing was replaced yet when there is no complete copy.
	[ -f "$ROSELA_SAVED/complete" ] || exit 0
	for f in bin web lib REVISION VERSION; do
		rm -rf "${ROSELA_PREFIX:?}/$f"
		[ ! -e "$ROSELA_SAVED/prefix/$f" ] || cp -a "$ROSELA_SAVED/prefix/$f" "$ROSELA_PREFIX/"
	done
	# Units that only the new release has are left without their program.
	for f in "$units"/rosela*; do
		[ ! -f "$f" ] || [ -f "$ROSELA_SAVED/units/$(basename "$f")" ] || rm -f "$f"
	done
	cp -a "$ROSELA_SAVED/units/." "$units/"
	cp -a "$ROSELA_SAVED/sbin/." "$sbin/"
	[ ! -f "$ROSELA_SAVED/Caddyfile" ] || cp -a "$ROSELA_SAVED/Caddyfile" "$caddyfile"
	systemctl daemon-reload
	sync
	;;
start-database)
	postgres_service start
	wait_for_writes
	;;
restore-database)
	target="${2:?a time}"
	data_dir="$(sed -n 's/^pg1-path=//p' "$PGBACKREST_CONF")"
	[ -n "$data_dir" ] || fail step_failed "no pg1-path in $PGBACKREST_CONF"
	systemctl stop rosela-backup.timer
	postgres_service stop
	[ ! -f "$data_dir/postmaster.pid" ] || fail step_failed "PostgreSQL is still running on $data_dir"
	pgbr restore --delta --type=time --target="$target" --target-action=promote
	postgres_service start
	wait_for_writes
	systemctl start rosela-backup.timer
	;;
start-old)
	systemctl restart rosela-api rosela-web
	allow rosela-worker
	systemctl start rosela.target rosela-worker
	allow caddy
	systemctl start caddy
	# After a power cut the new agent may be the one that is running.
	systemctl try-restart --no-block rosela-updater.service
	;;
*)
	fail step_failed "unknown step $1"
	;;
esac
