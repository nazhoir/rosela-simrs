#!/bin/sh
# SPDX-License-Identifier: AGPL-3.0-or-later
# Builds the PostgreSQL image, takes a backup, deletes data, restores to a
# point in time and checks that the data is back. Needs Docker. Run by CI.
set -eu
image=rosela-postgres:smoke
docker build -q -f infra/docker/postgres.Dockerfile -t "$image" . >/dev/null
for v in data sock repo; do docker volume create "rosela-smoke-$v" >/dev/null; done
cleanup() {
	docker rm -f rosela-smoke >/dev/null 2>&1 || true
	for v in data sock repo; do docker volume rm -f "rosela-smoke-$v" >/dev/null 2>&1 || true; done
}
trap cleanup EXIT
mounts="-v rosela-smoke-data:/var/lib/postgresql/data -v rosela-smoke-sock:/var/run/postgresql -v rosela-smoke-repo:/backups"
envs="-e POSTGRES_USER=rosela -e POSTGRES_DB=rosela -e POSTGRES_PASSWORD=smoke -e ROSELA_BACKUP_PASSPHRASE=smoke-test-passphrase"
# shellcheck disable=SC2086
docker run -d --name rosela-smoke $envs $mounts "$image" >/dev/null
sql() { docker exec -u postgres rosela-smoke psql -U rosela -d rosela -tAc "$1"; }
until docker exec rosela-smoke pg_isready -q -U rosela -d rosela; do sleep 1; done
sleep 2
docker exec -u postgres rosela-smoke rosela-pgbackrest stanza-create
docker exec -u postgres rosela-smoke rosela-pgbackrest check
sql "CREATE TABLE smoke (n int); INSERT INTO smoke SELECT generate_series(1, 100);"
docker exec -u postgres rosela-smoke rosela-pgbackrest backup --type=full
# pgBackRest keeps the backup's stop time in whole seconds, and a time
# restore only uses a backup that stopped before the target. A target taken
# in the same second as the stop finds no backup, so let that second pass.
sleep 2
sql "INSERT INTO smoke SELECT generate_series(101, 150);"
target="$(sql "SELECT now()")"
sleep 1
sql "DELETE FROM smoke; SELECT pg_switch_wal();" >/dev/null
sleep 3
docker stop rosela-smoke >/dev/null
# shellcheck disable=SC2086
docker run --rm -u postgres $envs $mounts --entrypoint rosela-restore "$image" --target "$target"
docker start rosela-smoke >/dev/null
until docker exec rosela-smoke pg_isready -q -U rosela -d rosela; do sleep 1; done
sleep 2
count="$(sql "SELECT count(*) FROM smoke")"
[ "$count" = 150 ] || { echo "expected 150 rows after the restore, found $count" >&2; exit 1; }
echo "Backup and point-in-time restore work ($count rows back)."
