#!/bin/sh
# SPDX-License-Identifier: AGPL-3.0-or-later
# Updates a real installation without Docker with the button's own API
# calls, under systemd:
#   1. 0.1.0 to a 0.2.0 whose API does not start: 0.1.0 has to come back,
#      with the database as it was just before;
#   2. 0.1.0 to a good 0.2.0, with the process that does the update killed
#      halfway.
#
#   scripts/native-update-smoke-test.sh releases DIR
#       As a normal user: builds both releases into DIR (needs Rust and Bun).
#       ROSELA_SMOKE_BIN names a folder with ready programs in 0.1.0/ and
#       0.2.0/ instead.
#   scripts/native-update-smoke-test.sh run DIR
#       As root, on a machine to throw away (Ubuntu 24.04 with systemd and
#       the packages named in infra/native/install.sh): installs and updates.
set -eu
root="$(cd "$(dirname "$0")/.." && pwd)"
mode="${1:?releases or run}"
mkdir -p "${2:?a folder}"
dir="$(cd "$2" && pwd)"
feed=http://127.0.0.1:18099

say() { echo "== $*"; }

releases() {
	work="$(mktemp -d)"
	trap 'rm -rf "$work"' EXIT
	cd "$root/apps/desktop"
	bunx tauri signer generate --ci -p smoke -w "$work/release.key" >/dev/null 2>&1
	TAURI_SIGNING_PRIVATE_KEY="$(cat "$work/release.key")"
	export TAURI_SIGNING_PRIVATE_KEY TAURI_SIGNING_PRIVATE_KEY_PASSWORD=smoke
	cp "$work/release.key.pub" "$dir/key.pub"
	mkdir -p "$work/digests"
	for name in rosela-api rosela-web rosela-postgres rosela-updater; do
		echo "sha256:$(printf '0%.0s' $(seq 64))" >"$work/digests/$name"
	done
	# Built from a copy: 0.2.0 has a migration that the repository does not.
	cd "$root"
	mkdir "$work/src"
	git ls-files -z --cached --others --exclude-standard | tar --null -T - -cf - | tar -C "$work/src" -xf -
	export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$root/target}" SQLX_OFFLINE=true
	[ -f apps/web/build/index.js ] || bun run --cwd apps/web build
	for version in 0.1.0 0.2.0; do
		say "Making release $version"
		bin="${ROSELA_SMOKE_BIN:-}/$version"
		if [ -z "${ROSELA_SMOKE_BIN:-}" ]; then
			[ "$version" = 0.1.0 ] || echo 'CREATE TABLE core.smoke_test (n int);' \
				>"$work/src/migrations/29990101000000_smoke_test.sql"
			# The list of migrations is read while compiling.
			grep -rl 'migrate!' "$work/src/crates" --include='*.rs' | xargs touch
			ROSELA_RELEASE_VERSION=$version cargo build --locked --manifest-path "$work/src/Cargo.toml" \
				-p rosela-api -p rosela-cli -p rosela-updater
			bin="$CARGO_TARGET_DIR/debug"
		fi
		top="$work/rosela-server-$version-linux-x86_64"
		out="$top/dist/rosela"
		mkdir -p "$out/bin"
		cp "$bin/rosela-api" "$bin/roselactl" "$bin/rosela-updater" "$(command -v bun)" "$out/bin/"
		strip "$out/bin/rosela-api" "$out/bin/roselactl" "$out/bin/rosela-updater"
		cp -R apps/web/build "$out/web"
		echo "$version" >"$out/VERSION"
		echo smoke >"$out/REVISION"
		cp -R infra "$top/infra"
		rm -f "$top/infra/.env"
		[ "$version" != 0.1.0 ] || cp -R "$top" "$dir/installed"
		# The good release, and for 0.2.0 one with an API that ends at once.
		for quality in good broken; do
			[ "$quality" = good ] || printf '#!/bin/sh\n[ "$1" = migrate ] || { echo broken on purpose >&2; exit 1; }\n' >"$out/bin/rosela-api"
			assets="$dir/$quality/download/v$version"
			mkdir -p "$assets"
			tar -C "$work" -czf "$assets/rosela-server-$version-linux-x86_64.tar.gz" "$(basename "$top")"
			tar -C "$top" --exclude=infra/native -czf "$assets/rosela-compose-$version.tar.gz" infra
			bun scripts/release/manifest.ts --version "$version" --base "$feed" --assets "$assets" --digests "$work/digests"
		done
	done
	for quality in good broken; do
		# 0.1.0 itself is never broken.
		rm -rf "$dir/$quality/latest"
		mkdir -p "$dir/$quality/latest/download"
		cp "$dir/$quality"/download/v0.2.0/latest.json* "$dir/$quality/latest/download/"
	done
}

run() {
	[ "$(id -u)" = 0 ] || { echo "run this as root" >&2; exit 1; }
	bun="$dir/installed/dist/rosela/bin/bun"
	cleanup() {
		status=$?
		if [ "$status" -ne 0 ]; then
			echo "--- state and logs" >&2
			cat /var/lib/rosela-updater/update.json /var/lib/rosela-updater/update.log >&2 || true
			journalctl --no-pager -n 40 -u rosela-updater -u rosela-update -u rosela-api -u caddy >&2 || true
		fi
		[ -z "${feed_pid:-}" ] || kill "$feed_pid" 2>/dev/null || true
		exit "$status"
	}
	trap cleanup EXIT
	field() { "$bun" -e 'let v = await Bun.stdin.json(); for (const k of process.argv[1].split(".")) v = v?.[k]; console.log(String(v ?? ""))' "$1"; }
	expect() { [ "$2" = "$3" ] || { echo "$1: expected '$2', found '$3'" >&2; exit 1; }; }

	ln -sfn "$dir/broken" "$dir/feed"
	"$bun" -e '
		const dir = process.argv[1];
		Bun.serve({ port: 18099, hostname: "127.0.0.1", async fetch(r) {
			const f = Bun.file(dir + new URL(r.url).pathname);
			return (await f.exists()) ? new Response(f) : new Response("", { status: 404 });
		}});' "$dir/feed" &
	feed_pid=$!

	say "Installing 0.1.0"
	install -d -m 750 /etc/rosela
	printf 'ROSELA_UPDATE_FEED="%s"\nROSELA_UPDATE_PUBLIC_KEY="%s"\n' "$feed" "$(cat "$dir/key.pub")" >/etc/rosela/updater.env
	"$dir/installed/infra/native/install.sh" --domain localhost
	setup_token="$(sed -n 's/^ROSELA__SECURITY__SETUP_TOKEN="\(.*\)"$/\1/p' /etc/rosela/rosela.env)"

	api() {
		method="$1" path="$2"
		shift 2
		curl -ksS --max-time 30 -X "$method" "https://localhost/api/v1$path" \
			-H 'Content-Type: application/json' -H 'X-Rosela-Client: native' \
			${token:+-H "Authorization: Bearer $token"} "$@"
	}
	sql() { runuser -u postgres -- psql -X -d rosela -Atc "$1"; }
	i=0
	until [ "$(api GET /health 2>/dev/null | field version 2>/dev/null)" = 0.1.0 ]; do
		i=$((i + 1))
		[ "$i" -lt 60 ] || { echo "0.1.0 does not answer" >&2; exit 1; }
		sleep 1
	done
	api POST /setup -d '{
		"setup_token": "'"$setup_token"'",
		"facility": { "code": "KLINIK-1", "name": "Klinik Contoh", "kind": "clinic" },
		"admin": { "username": "admin", "display_name": "Admin", "password": "kuda-baterai-staples-benar" },
		"telemetry": { "update_check": false, "register_facility": false, "public_listing": false, "basic_stats": false }
	}'
	token="$(api POST /auth/login -d '{"username":"admin","password":"kuda-baterai-staples-benar"}' | field access_token)"
	[ -n "$token" ] || { echo "signing in failed" >&2; exit 1; }
	migrations="$(sql 'SELECT count(*) FROM _sqlx_migrations')"
	# Waits for one of the given phases, or fails when it ends otherwise.
	wait_for() {
		i=0
		while :; do
			phase="$(field job.phase </var/lib/rosela-updater/update.json 2>/dev/null || true)"
			for wanted in "$@"; do [ "$phase" != "$wanted" ] || return 0; done
			case "$phase" in done | failed | rolled_back | broken) i=6000 ;; esac
			i=$((i + 1))
			[ "$i" -lt 3000 ] || { echo "waited for $*, but the update is $phase" >&2; exit 1; }
			sleep 0.2
		done
	}

	say "Updating to 0.2.0, which does not start"
	expect "offer" 0.2.0 "$(api POST /system/update/check | field offer.version)"
	sql 'CREATE TABLE work (n int); INSERT INTO work VALUES (1);' >/dev/null
	expect "started" preparing "$(api POST /system/update/start -d '{"version":"0.2.0"}' | field job.phase)"
	wait_for rolled_back
	# The same sign-in still works, and the page gets the reason.
	expect "error" not_healthy "$(api GET /system/update | field job.error)"
	expect "version in use" 0.1.0 "$(api GET /health | field version)"
	expect "installed version" 0.1.0 "$(cat /opt/rosela/VERSION)"
	expect "migrations" "$migrations" "$(sql 'SELECT count(*) FROM _sqlx_migrations')"
	expect "work kept" 1 "$(sql 'SELECT count(*) FROM work')"
	sql 'INSERT INTO work VALUES (2);' >/dev/null

	say "Updating to a good 0.2.0, with a power cut"
	ln -sfn "$dir/good" "$dir/feed"
	expect "offer" 0.2.0 "$(api POST /system/update/check | field offer.version)"
	api POST /system/update/start -d '{"version":"0.2.0"}' >/dev/null
	wait_for stopping installing migrating starting
	systemctl kill --signal=KILL rosela-update.service
	echo "killed while $(field job.phase </var/lib/rosela-updater/update.json)"
	wait_for "done"
	expect "version in use" 0.2.0 "$(api GET /health | field version)"
	expect "installed version" 0.2.0 "$(cat /opt/rosela/VERSION)"
	expect "warnings" "" "$(field job.warnings </var/lib/rosela-updater/update.json)"
	expect "migrations" "$((migrations + 1))" "$(sql 'SELECT count(*) FROM _sqlx_migrations')"
	expect "work kept" 2 "$(sql 'SELECT count(*) FROM work')"
	sleep 3
	expect "version of the agent" 0.2.0 "$(/opt/rosela/bin/rosela-updater status | field version)"
	for unit in rosela-api rosela-worker rosela-web rosela-updater caddy; do
		systemctl is-active --quiet "$unit" || { echo "$unit does not run" >&2; exit 1; }
	done
	say "The update agent works."
}

case "$mode" in
releases) releases ;;
run) run ;;
*) echo "releases or run" >&2; exit 1 ;;
esac
