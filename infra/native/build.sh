#!/bin/sh
# SPDX-License-Identifier: AGPL-3.0-or-later
# Builds a release for a server without Docker, as a normal user:
#   infra/native/build.sh            # writes dist/rosela/
# Needs Rust (rustup, stable) and Bun 1.x on the PATH. No database is
# needed: queries are checked against the committed .sqlx/ data.
# Then, as root: infra/native/install.sh --domain simrs.example.org
set -eu
root="$(cd "$(dirname "$0")/../.." && pwd)"
out="${ROSELA_DIST:-$root/dist/rosela}"

for tool in cargo bun; do
	command -v "$tool" >/dev/null || { echo "$tool is not on the PATH" >&2; exit 1; }
done

cd "$root"
echo "Building the API, worker, roselactl and update agent..."
SQLX_OFFLINE=true cargo build --locked --release -p rosela-api -p rosela-cli -p rosela-updater
echo "Building the web app..."
export VITE_ROSELA_VERSION="${ROSELA_RELEASE_VERSION:-}"
bun install --frozen-lockfile --filter '@rosela/web'
bun run --cwd apps/web build

rm -rf "$out"
mkdir -p "$out/bin" "$out/web"
cp target/release/rosela-api target/release/roselactl target/release/rosela-updater "$out/bin/"
# The web service runs on the same Bun that built it.
cp "$(command -v bun)" "$out/bin/bun"
cp -R apps/web/build/. "$out/web/"
chmod 755 "$out/bin/"*
git rev-parse --short HEAD >"$out/REVISION" 2>/dev/null || echo unknown >"$out/REVISION"
# The release workflow sets ROSELA_RELEASE_VERSION; roselactl knows the rest.
"$out/bin/roselactl" --version | cut -d' ' -f2 >"$out/VERSION"
echo "Release ready in $out (version $(cat "$out/VERSION"), revision $(cat "$out/REVISION"))."
