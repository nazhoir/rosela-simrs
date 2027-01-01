#!/bin/sh
# SPDX-License-Identifier: AGPL-3.0-or-later
# The steps of an update of a Compose installation, one verb per call. Run by
# rosela-updater (crates/updater), in a container next to the project; not
# meant to be run by hand (infra/upgrade.sh is). Every verb can be repeated.
#
#   ROSELA_COMPOSE_DIR      the installation's infra/ folder on the host
#   ROSELA_COMPOSE_PROJECT, ROSELA_COMPOSE_FILES, ROSELA_COMPOSE_ENV
#                           how it was started (files separated by commas)
#   ROSELA_NEW              infra/ of the new release
#   ROSELA_PRISTINE         infra/ of the installed release, as released
#   ROSELA_SAVED            where the replaced files are kept
#   ROSELA_TO               the new version
#
# A line "rosela-error: <code>" or "rosela-warning: <code>" on standard error
# names what the update page shows (rosela_release::agent::codes).
set -eu

dir="$ROSELA_COMPOSE_DIR"
env_file="$ROSELA_COMPOSE_ENV"
tag="v$ROSELA_TO"

fail() {
	code="$1"
	shift
	[ $# -eq 0 ] || echo "$*" >&2
	echo "rosela-error: $code" >&2
	exit 1
}

# docker compose on the project as it was started, with the given main file
# in place of its compose.yaml.
compose_with() {
	main="$1"
	shift
	files=""
	old_ifs="$IFS"
	IFS=,
	for f in $ROSELA_COMPOSE_FILES; do
		[ "$f" = "$dir/compose.yaml" ] && f="$main"
		files="$files,-f,$f"
	done
	# shellcheck disable=SC2086
	set -- ${files#,} "$@"
	IFS="$old_ifs"
	docker compose --progress quiet -p "$ROSELA_COMPOSE_PROJECT" \
		--project-directory "$dir" --env-file "$env_file" "$@"
}
compose() { compose_with "$dir/compose.yaml" "$@"; }
# The new release before it is installed.
compose_new() { ROSELA_VERSION="$tag" compose_with "$ROSELA_NEW/compose.yaml" "$@"; }

setting() {
	sed -n "s/^[[:space:]]*$1=//p" "$env_file" | tail -n 1 | tr -d '\r' | sed "s/^[\"']//; s/[\"'][[:space:]]*\$//"
}

psql() {
	compose exec -T -u postgres postgres psql -X -q -v ON_ERROR_STOP=1 -U rosela -d rosela -Atc "$1"
}

wait_for_postgres() {
	i=0
	# A restore replays the log first; it is over when the database accepts writes.
	until [ "$(psql 'SELECT pg_is_in_recovery()' 2>/dev/null)" = f ]; do
		i=$((i + 1))
		[ "$i" -lt 1800 ] || fail step_failed "PostgreSQL did not come up"
		sleep 2
	done
}

# The files of infra/ that a running installation uses.
FILES="compose.yaml Caddyfile upgrade.sh restore.sh .env.example"

# Replaces a file's contents but keeps its owner, mode and inode (the
# Caddyfile is mounted into a container by inode).
put() {
	if [ -e "$2" ]; then
		cat "$1" >"$2"
	else
		cp "$1" "$2"
		chown "$(stat -c %u:%g "$dir")" "$2"
	fi
}

caddyfile_edited() {
	[ -f "$dir/Caddyfile" ] && ! cmp -s "$dir/Caddyfile" "$ROSELA_PRISTINE/Caddyfile" &&
		! cmp -s "$dir/Caddyfile" "$ROSELA_NEW/Caddyfile"
}

case "${1:?a verb}" in
prepare)
	[ -f "$dir/compose.yaml" ] || fail step_failed "there is no compose.yaml in $dir"
	[ -w "$dir/compose.yaml" ] && [ -w "$env_file" ] || fail step_failed "$dir cannot be written to"
	# Replacing an edited compose.yaml would undo the edit.
	cmp -s "$dir/compose.yaml" "$ROSELA_PRISTINE/compose.yaml" || fail compose_changed
	free="$(df -Pm "$ROSELA_NEW" | awk 'NR == 2 { print $4 }')"
	[ "$free" -ge 2048 ] || fail disk_full "$free MB free, 2048 MB needed"
	problem="$(compose_new config --quiet 2>&1)" || fail env_incomplete "$problem"
	# Images that are not Rosela's (Caddy, Valkey), so the stop is short.
	compose_new pull --policy missing redis caddy
	# What an earlier update kept.
	rm -rf "$ROSELA_SAVED"
	if caddyfile_edited; then echo "rosela-warning: caddyfile_kept" >&2; fi
	;;
pull)
	name="${2:?an image}"
	digest="${3:?a digest}"
	registry="$(setting ROSELA_REGISTRY)"
	image="${registry:-ghcr.io/nazhoir}/$name"
	# By digest, which the signed release names: whatever the registry has
	# under the tag does not matter.
	docker pull --quiet "$image@$digest"
	docker tag "$image@$digest" "$image:$tag"
	;;
check)
	compose_new run --rm -T --no-deps --entrypoint roselactl migrate upgrade --dry-run
	;;
backup)
	compose exec -T backup rosela-pgbackrest backup --type=diff
	;;
stop)
	# Caddy first: nobody can start something that would be cut off.
	compose stop caddy
	compose stop api worker web
	;;
schema)
	psql "SELECT count(*) || ':' || coalesce(max(version), 0) FROM public._sqlx_migrations WHERE success"
	;;
mark)
	psql "SELECT clock_timestamp()"
	# A restore stops at the first change after this moment.
	sleep 1
	;;
install)
	if [ ! -f "$ROSELA_SAVED/complete" ]; then
		rm -rf "$ROSELA_SAVED"
		mkdir -p "$ROSELA_SAVED/infra"
		for f in $FILES; do
			[ ! -f "$dir/$f" ] || cp -p "$dir/$f" "$ROSELA_SAVED/infra/$f"
		done
		cp -p "$env_file" "$ROSELA_SAVED/env"
		sync
		touch "$ROSELA_SAVED/complete"
	fi
	kept=no
	if caddyfile_edited; then kept=yes; fi
	for f in $FILES; do
		if [ "$f" = Caddyfile ] && [ "$kept" = yes ]; then
			put "$ROSELA_NEW/$f" "$dir/Caddyfile.new"
		else
			put "$ROSELA_NEW/$f" "$dir/$f"
		fi
	done
	if [ "$kept" = yes ]; then echo "rosela-warning: caddyfile_kept" >&2; fi
	edited="$(mktemp)"
	if grep -q '^[[:space:]]*ROSELA_VERSION=' "$env_file"; then
		sed "s/^[[:space:]]*ROSELA_VERSION=.*/ROSELA_VERSION=$tag/" "$env_file" >"$edited"
	else
		{ cat "$env_file"; printf '\nROSELA_VERSION=%s\n' "$tag"; } >"$edited"
	fi
	cat "$edited" >"$env_file"
	rm -f "$edited"
	sync
	;;
migrate)
	compose up -d --wait postgres redis
	compose run --rm -T --no-deps --entrypoint roselactl migrate upgrade
	;;
start-core)
	compose up -d api web
	;;
before-open)
	compose run --rm -T --no-deps caddy caddy validate --config /etc/caddy/Caddyfile
	;;
open)
	# The Caddyfile is a mounted file: a new one is only read by a new start.
	compose up -d --force-recreate --no-deps caddy
	;;
background)
	compose up -d --remove-orphans
	# Keep this version and the one before it.
	registry="$(setting ROSELA_REGISTRY)"
	docker images --format '{{.Repository}}:{{.Tag}}' | while IFS= read -r image; do
		case "$image" in
		*":$tag" | *":v$ROSELA_FROM" | *:latest) ;;
		"${registry:-ghcr.io/nazhoir}"/rosela-*:v*) docker rmi "$image" >/dev/null 2>&1 || true ;;
		esac
	done
	;;
restore-files)
	# Nothing was replaced yet when there is no complete copy.
	[ -f "$ROSELA_SAVED/complete" ] || exit 0
	for f in $FILES; do
		[ ! -f "$ROSELA_SAVED/infra/$f" ] || put "$ROSELA_SAVED/infra/$f" "$dir/$f"
	done
	cat "$ROSELA_SAVED/env" >"$env_file"
	sync
	;;
start-database)
	compose up -d --wait postgres
	wait_for_postgres
	;;
restore-database)
	target="${2:?a time}"
	compose stop backup postgres
	compose run --rm -T --no-deps --user postgres --entrypoint rosela-restore postgres --target "$target"
	compose up -d --wait postgres
	wait_for_postgres
	;;
start-old)
	compose up -d
	;;
*)
	fail step_failed "unknown step $1"
	;;
esac
