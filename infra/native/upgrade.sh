#!/bin/sh
# SPDX-License-Identifier: AGPL-3.0-or-later
# Upgrades a server without Docker to a new release, from the repository:
#   git pull && infra/native/build.sh
#   sudo infra/native/upgrade.sh          # or: sudo rosela-upgrade --dist DIR
#   1. takes a differential backup and stops if it fails,
#   2. checks the database and the audit log with the new roselactl,
#   3. stops Rosela, installs the release and applies migrations
#      (roselactl upgrade, recorded in the audit log),
#   4. starts Rosela again.
# If anything goes wrong after step 1, rosela-restore brings the database
# back to the backup.
set -eu
here="$(cd "$(dirname "$0")" && pwd)"
if [ -f "$here/lib.sh" ]; then
	. "$here/lib.sh"
	dist="$(cd "$here/../.." && pwd)/dist/rosela"
else
	. /opt/rosela/lib/rosela-native.sh
	dist=""
fi
[ "${1:-}" = "--dist" ] && dist="${2:?--dist needs a directory}"
require_root
{ [ -n "$dist" ] && [ -x "$dist/bin/roselactl" ]; } || die "no release found; give --dist DIR (from infra/native/build.sh)"
installer="$(cd "$dist/../.." 2>/dev/null && pwd)/infra/native/install.sh"
[ -x "$installer" ] || die "run this from the repository that built $dist"

echo "Upgrading $(cat "$ROSELA_PREFIX/REVISION" 2>/dev/null || echo unknown) to $(cat "$dist/REVISION" 2>/dev/null || echo unknown)."
echo "Taking a backup before the upgrade..."
runuser -u postgres -- "$ROSELA_PREFIX/bin/rosela-backup" diff
# The new roselactl checks the database before anything is stopped.
check="$(mktemp -d)"
trap 'rm -rf "$check"' EXIT
chmod 755 "$check"
install -m 755 "$dist/bin/roselactl" "$check/roselactl"
ROSELACTL="$check/roselactl" ctl upgrade --dry-run
had_updater=no
[ ! -f /etc/systemd/system/rosela-updater.service ] || had_updater=yes
systemctl stop rosela.target
"$installer" --dist "$dist" --files-only
ctl upgrade
systemctl start rosela.target
# The update button; it stays off where an administrator turned it off.
if [ "$had_updater" = no ] || systemctl is-enabled --quiet rosela-updater.service; then
	systemctl enable --quiet rosela-updater.service
	systemctl restart rosela-updater.service
fi
echo "Upgrade finished."
