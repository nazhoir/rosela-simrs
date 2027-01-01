# SPDX-License-Identifier: AGPL-3.0-or-later
# Shared helpers for the scripts of a server without Docker. Sourced, not run.

ROSELA_ETC="${ROSELA_ETC:-/etc/rosela}"
ROSELA_PREFIX="${ROSELA_PREFIX:-/opt/rosela}"
PGBACKREST_CONF="${PGBACKREST_CONF:-/etc/pgbackrest/pgbackrest.conf}"

die() {
	echo "rosela: $*" >&2
	exit 1
}

require_root() {
	[ "$(id -u)" = 0 ] || die "run this as root (sudo $0)"
}

# Exports KEY="value" lines from a systemd environment file without letting
# the shell expand anything in the values.
load_env() {
	[ -r "$1" ] || die "cannot read $1"
	while IFS= read -r line || [ -n "$line" ]; do
		case "$line" in '' | '#'*) continue ;; esac
		key="${line%%=*}"
		value="${line#*=}"
		value="${value#\"}"
		value="${value%\"}"
		export "$key=$value"
	done <"$1"
}

# Runs pgBackRest as the postgres user against the Rosela stanza.
pgbr() {
	runuser -u postgres -- pgbackrest --config="$PGBACKREST_CONF" --stanza=rosela "$@"
}

# Runs roselactl (installed, or the one given in ROSELACTL) as the rosela
# user, with the runtime and schema-owner settings.
ctl() {
	(
		load_env "$ROSELA_ETC/rosela.env"
		load_env "$ROSELA_ETC/owner.env"
		cd /var/lib/rosela || exit 1
		exec runuser -u rosela -- "${ROSELACTL:-$ROSELA_PREFIX/bin/roselactl}" "$@"
	)
}

# Starts or stops PostgreSQL and waits until that is done. On Debian and
# Ubuntu `postgresql` only stands for the clusters' own units, and
# `systemctl stop postgresql` returns while those are still stopping.
postgres_service() {
	units="$(systemctl show postgresql --property=Wants --value | tr ' ' '\n' | grep '^postgresql@' || true)"
	# shellcheck disable=SC2086
	systemctl "$1" ${units:-postgresql}
}

wait_for_postgres() {
	i=0
	until runuser -u postgres -- pg_isready -q; do
		i=$((i + 1))
		[ "$i" -lt 60 ] || die "PostgreSQL did not come up"
		sleep 1
	done
}
