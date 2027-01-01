#!/bin/sh
# SPDX-License-Identifier: AGPL-3.0-or-later
# Updates a real Compose installation with the update agent, in Docker:
#   1. 0.1.0 to 0.2.0, with the process that does the update killed halfway;
#   2. 0.2.0 to 0.3.0, whose API does not start: the agent has to put 0.2.0
#      back, and the database as it was just before;
#   3. with a package that is not the released one, which it has to refuse;
#   4. with an edited compose.yaml, which the agent has to leave alone.
# The agent, its scripts, compose.yaml, PostgreSQL and the backups are the
# real ones; the API and the web app are stand-ins (scripts/update-smoke/).
# Needs Docker with Compose, Bun, and Rust with the musl target. Run by CI.
#
# ROSELA_SMOKE_POSTGRES names a ready PostgreSQL image, instead of building it.
set -eu
root="$(cd "$(dirname "$0")/.." && pwd)"
work="$(mktemp -d)"
feed_port=18099
registry_port=15099
project=rosela-update-smoke
dir="$work/installation/infra"

compose() { docker compose --progress quiet -f "$dir/compose.yaml" --env-file "$dir/.env" -p "$project" "$@"; }
cleanup() {
	status=$?
	if [ "$status" -ne 0 ]; then
		echo "--- state and log of the agent" >&2
		compose exec -T updater sh -c 'cat /var/lib/rosela-updater/update.json /var/lib/rosela-updater/update.log' >&2 || true
		compose ps -a >&2 || true
		compose logs --tail 20 updater api postgres >&2 || true
		docker logs rosela-update >&2 2>/dev/null || true
	fi
	docker rm -f rosela-update rosela-smoke-registry >/dev/null 2>&1 || true
	compose down -v --remove-orphans >/dev/null 2>&1 || true
	[ -z "${feed_pid:-}" ] || kill "$feed_pid" 2>/dev/null || true
	docker images --format '{{.Repository}}:{{.Tag}}' | grep "^localhost:$registry_port/" | xargs -r docker rmi -f >/dev/null 2>&1 || true
	rm -rf "$work"
	exit "$status"
}
trap cleanup EXIT

say() { echo "== $*"; }
field() { bun -e 'let v = await Bun.stdin.json(); for (const k of process.argv[1].split(".")) v = v?.[k]; console.log(String(v ?? ""))' "$1"; }

# --- Releases 0.1.0, 0.2.0 and 0.3.0 in a registry and a feed of their own -----
docker run -d --name rosela-smoke-registry -p "127.0.0.1:$registry_port:5000" registry:2 >/dev/null
gateway="$(docker network inspect bridge --format '{{(index .IPAM.Config 0).Gateway}}')"
feed="http://$gateway:$feed_port"
cd "$root/apps/desktop"
bunx tauri signer generate --ci -p smoke -w "$work/release.key" >/dev/null 2>&1
TAURI_SIGNING_PRIVATE_KEY="$(cat "$work/release.key")"
ROSELA_UPDATE_PUBLIC_KEY="$(cat "$work/release.key.pub")"
export TAURI_SIGNING_PRIVATE_KEY TAURI_SIGNING_PRIVATE_KEY_PASSWORD=smoke ROSELA_UPDATE_PUBLIC_KEY
cd "$root"

postgres="${ROSELA_SMOKE_POSTGRES:-}"
if [ -z "$postgres" ]; then
	postgres=rosela-postgres:smoke
	docker build -q -f infra/docker/postgres.Dockerfile -t "$postgres" . >/dev/null
fi
push() {
	docker push -q "$1:v$version" >/dev/null
	docker inspect --format '{{index .RepoDigests 0}}' "$1:v$version" | sed 's/.*@//' >"$work/digests/$2"
}
migrations=""
for version in 0.1.0 0.2.0 0.3.0; do
	say "Making release $version"
	migrations="${migrations:+$migrations }$(echo "$version" | cut -d. -f2)"
	broken=0
	[ "$version" != 0.3.0 ] || broken=1
	image="$work/image-$version"
	release="$work/feed/download/v$version"
	mkdir -p "$image" "$release" "$work/digests"
	ROSELA_RELEASE_VERSION=$version cargo build --locked -q --target x86_64-unknown-linux-musl -p rosela-updater
	cp "${CARGO_TARGET_DIR:-target}/x86_64-unknown-linux-musl/debug/rosela-updater" scripts/update-smoke/stub.ts "$image/"
	cat >"$image/app.Dockerfile" <<-EOF
		FROM oven/bun:1-alpine
		COPY stub.ts /stub.ts
		RUN printf '#!/bin/sh\nexec bun /stub.ts roselactl "\$@"\n' >/usr/local/bin/roselactl && chmod 755 /usr/local/bin/roselactl
		ENV STUB_VERSION=$version STUB_BROKEN=$broken STUB_MIGRATIONS="$migrations"
		ENTRYPOINT ["bun", "/stub.ts", "rosela-api"]
	EOF
	cat >"$image/web.Dockerfile" <<-EOF
		FROM oven/bun:1-alpine
		COPY stub.ts /stub.ts
		ENV STUB_VERSION=$version STUB_MIGRATIONS=""
		ENTRYPOINT ["bun", "/stub.ts", "web"]
	EOF
	cat >"$image/updater.Dockerfile" <<-EOF
		FROM docker:29-cli
		COPY rosela-updater /usr/local/bin/rosela-updater
		ENTRYPOINT ["/usr/local/bin/rosela-updater"]
	EOF
	repository="localhost:$registry_port/rosela"
	docker build -q -f "$image/app.Dockerfile" -t "$repository-api:v$version" "$image" >/dev/null
	docker build -q -f "$image/web.Dockerfile" -t "$repository-web:v$version" "$image" >/dev/null
	docker build -q -f "$image/updater.Dockerfile" -t "$repository-updater:v$version" "$image" >/dev/null
	docker tag "$postgres" "$repository-postgres:v$version"
	for name in api web postgres updater; do push "$repository-$name" "rosela-$name"; done
	# The Compose files differ a little between releases, as real ones do.
	rm -rf "$work/package"
	mkdir -p "$work/package"
	cp -r infra "$work/package/infra"
	rm -rf "$work/package/infra/native" "$work/package/infra/.env"
	echo "# Release $version" >>"$work/package/infra/compose.yaml"
	# Other ports than the ones a developer may be using.
	sed -i "s/'80:80'/'127.0.0.1:18080:80'/; s/'443:443'/'127.0.0.1:18443:443'/" "$work/package/infra/compose.yaml"
	[ "$version" != 0.1.0 ] || cp -r "$work/package" "$work/installation"
	tar -C "$work/package" -czf "$release/rosela-compose-$version.tar.gz" infra
	echo unused >"$release/rosela-server-$version-linux-x86_64.tar.gz"
	bun scripts/release/manifest.ts --version "$version" --base "$feed" --assets "$release" --digests "$work/digests" >/dev/null
done
publish() {
	mkdir -p "$work/feed/latest/download"
	cp "$work/feed/download/v$1/latest.json" "$work/feed/download/v$1/latest.json.sig" "$work/feed/latest/download/"
}
bun -e '
	const [dir, hostname, port] = process.argv.slice(1);
	Bun.serve({ port: Number(port), hostname, async fetch(r) {
		const f = Bun.file(dir + new URL(r.url).pathname);
		return (await f.exists()) ? new Response(f) : new Response("", { status: 404 });
	}});' "$work/feed" "$gateway" "$feed_port" &
feed_pid=$!
sleep 1
kill -0 "$feed_pid" || { echo "the release feed did not start" >&2; exit 1; }

# --- An installation of 0.1.0 --------------------------------------------------
say "Installing 0.1.0"
cat >"$dir/.env" <<EOF
# A comment that has to stay.
ROSELA_DOMAIN=localhost
POSTGRES_PASSWORD=smoke
ROSELA_DB_RUNTIME_PASSWORD=smoke-runtime-password
ROSELA_DATA_KEY=AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=
ROSELA_BACKUP_PASSPHRASE=smoke-test-passphrase
ROSELA_REGISTRY=localhost:$registry_port
ROSELA_VERSION=v0.1.0
ROSELA_UPDATE_FEED=$feed
ROSELA_UPDATE_PUBLIC_KEY=$ROSELA_UPDATE_PUBLIC_KEY
EOF
compose up -d --wait postgres
compose up -d
agent() { compose exec -T updater rosela-updater "$@"; }
sql() { compose exec -T postgres psql -U rosela -d rosela -Atc "$1"; }
state() { compose exec -T updater cat /var/lib/rosela-updater/update.json 2>/dev/null | field "job.$1" 2>/dev/null || true; }
public() { curl -ksS --max-time 5 https://localhost:18443/api/v1/health | field version; }
# Waits for one of the given phases, or fails when the update ends otherwise.
wait_for() {
	i=0
	while :; do
		phase="$(state phase)"
		for wanted in "$@"; do [ "$phase" != "$wanted" ] || return 0; done
		case "$phase" in done | failed | rolled_back | broken) i=6000 ;; esac
		i=$((i + 1))
		[ "$i" -lt 3000 ] || { echo "waited for $*, but the update is $phase" >&2; exit 1; }
		sleep 0.2
	done
}
expect() { [ "$2" = "$3" ] || { echo "$1: expected '$2', found '$3'" >&2; exit 1; }; }
i=0
until compose exec -T backup rosela-pgbackrest info 2>/dev/null | grep -q 'full backup'; do
	i=$((i + 1))
	[ "$i" -lt 120 ] || { echo "no first backup" >&2; exit 1; }
	sleep 1
done
expect "version in use" 0.1.0 "$(public)"
sql "CREATE TABLE work (n int); INSERT INTO work VALUES (1);" >/dev/null

# --- 1. An update that is cut short ------------------------------------------------
say "Updating to 0.2.0, with a power cut"
publish 0.2.0
expect "offer" 0.2.0 "$(agent check | field offer.version)"
expect "blocked" "" "$(agent status | field offer.blocked)"
agent start --version 0.2.0 >/dev/null
wait_for stopping installing migrating starting
docker rm -f rosela-update >/dev/null
echo "killed while $(state phase)"
wait_for "done"
expect "version in use" 0.2.0 "$(public)"
expect "warnings" "" "$(state warnings)"
expect "version of the agent" 0.2.0 "$(agent status | field version)"
expect "version in .env" ROSELA_VERSION=v0.2.0 "$(grep ROSELA_VERSION "$dir/.env")"
grep -q '^# A comment that has to stay.$' "$dir/.env"
grep -q '^# Release 0.2.0$' "$dir/compose.yaml"
expect "migrations" 1,2 "$(sql "SELECT string_agg(version::text, ',' ORDER BY version) FROM _sqlx_migrations")"

# --- 2. An update to a version that does not work ------------------------------------
say "Updating to 0.3.0, which does not start"
publish 0.3.0
sql "INSERT INTO work VALUES (2);" >/dev/null
agent check >/dev/null
agent start --version 0.3.0 >/dev/null
wait_for rolled_back
expect "error" not_healthy "$(state error)"
expect "failed in" starting "$(state failed_in)"
expect "version in use" 0.2.0 "$(public)"
expect "version in .env" ROSELA_VERSION=v0.2.0 "$(grep ROSELA_VERSION "$dir/.env")"
grep -q '^# Release 0.2.0$' "$dir/compose.yaml"
expect "work kept" 1,2 "$(sql "SELECT string_agg(n::text, ',' ORDER BY n) FROM work")"
expect "table of 0.3.0" "" "$(sql "SELECT to_regclass('migration_3')")"
sql "INSERT INTO work VALUES (3);" >/dev/null

# --- 3. Another package than the signed one ----------------------------------------------
say "Updating with a changed package"
package="$work/feed/download/v0.3.0/rosela-compose-0.3.0.tar.gz"
cp "$package" "$work/package.tar.gz"
printf x >>"$package"
agent start --version 0.3.0 >/dev/null
wait_for failed
expect "error" bad_release "$(state error)"
mv "$work/package.tar.gz" "$package"

# --- 4. An edited compose.yaml ---------------------------------------------------------
say "Updating with an edited compose.yaml"
echo "# edited here" >>"$dir/compose.yaml"
agent start --version 0.3.0 >/dev/null
wait_for failed
expect "error" compose_changed "$(state error)"
expect "version in use" 0.2.0 "$(public)"
tail -n 1 "$dir/compose.yaml" | grep -q '^# edited here$'

say "The update agent works."
