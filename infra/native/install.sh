#!/bin/sh
# SPDX-License-Identifier: AGPL-3.0-or-later
# Installs Rosela on one Debian 12 or Ubuntu 24.04 server without Docker,
# from a release made by infra/native/build.sh:
#   sudo apt install postgresql redis-server pgbackrest caddy openssl
#   infra/native/build.sh
#   sudo infra/native/install.sh --domain simrs.example.org
# Safe to run again: secrets already in /etc/rosela are kept, and the
# database, its roles and the backups are left as they are.
#
# Options:
#   --domain NAME      domain users open (needed the first time)
#   --dist DIR         release to install (default: dist/rosela)
#   --backup-dir DIR   pgBackRest repository on disk (default:
#                      /var/backups/rosela; put it on another disk or a NAS)
#   --files-only       only copy the release, scripts and units (used by
#                      upgrade.sh); no database, secret or service changes
set -eu
here="$(cd "$(dirname "$0")" && pwd)"
repo="$(cd "$here/../.." && pwd)"
. "$here/lib.sh"

domain=""
dist="$repo/dist/rosela"
backup_dir=""
files_only=no
while [ $# -gt 0 ]; do
	case "$1" in
	--domain) domain="${2:?--domain needs a name}"; shift 2 ;;
	--dist) dist="${2:?--dist needs a directory}"; shift 2 ;;
	--backup-dir) backup_dir="${2:?--backup-dir needs a directory}"; shift 2 ;;
	--files-only) files_only=yes; shift ;;
	*) die "unknown option $1 (see the top of $0)" ;;
	esac
done

require_root
[ -x "$dist/bin/rosela-api" ] || die "no release in $dist; run infra/native/build.sh first"

# A random value that is safe inside a PostgreSQL URL.
secret() { openssl rand -base64 48 | tr -dc 'A-Za-z0-9' | cut -c1-"${1:-32}"; }

install_files() {
	echo "Installing the release from $dist ($(cat "$dist/REVISION" 2>/dev/null || echo unknown))..."
	id rosela >/dev/null 2>&1 ||
		useradd --system --home-dir /var/lib/rosela --shell /usr/sbin/nologin rosela
	install -d -o rosela -g rosela -m 750 /var/lib/rosela
	install -d -m 755 "$ROSELA_PREFIX" "$ROSELA_PREFIX/bin" "$ROSELA_PREFIX/lib"
	install -m 755 "$dist/bin/rosela-api" "$dist/bin/roselactl" "$dist/bin/rosela-updater" \
		"$dist/bin/bun" "$ROSELA_PREFIX/bin/"
	rm -rf "$ROSELA_PREFIX/web.new"
	cp -R "$dist/web" "$ROSELA_PREFIX/web.new"
	chown -R root:root "$ROSELA_PREFIX/web.new"
	chmod -R go-w "$ROSELA_PREFIX/web.new"
	rm -rf "$ROSELA_PREFIX/web"
	mv "$ROSELA_PREFIX/web.new" "$ROSELA_PREFIX/web"
	cp "$dist/REVISION" "$ROSELA_PREFIX/REVISION" 2>/dev/null || true
	cp "$dist/VERSION" "$ROSELA_PREFIX/VERSION" 2>/dev/null || true

	install -m 644 "$here/lib.sh" "$ROSELA_PREFIX/lib/rosela-native.sh"
	install -m 755 "$here/backup.sh" "$ROSELA_PREFIX/bin/rosela-backup"
	install -m 755 "$here/roselactl.sh" /usr/local/sbin/roselactl
	install -m 755 "$here/restore.sh" /usr/local/sbin/rosela-restore
	install -m 755 "$here/upgrade.sh" /usr/local/sbin/rosela-upgrade
	install -m 644 "$here"/systemd/* /etc/systemd/system/
	systemctl daemon-reload
}

install_files
[ "$files_only" = yes ] && exit 0

for tool in psql pg_isready pgbackrest caddy openssl systemctl runuser; do
	command -v "$tool" >/dev/null || die "$tool is missing; see the apt line at the top of $0"
done
if systemctl cat valkey-server.service >/dev/null 2>&1; then
	redis_service=valkey-server
	redis_conf=/etc/valkey/valkey.conf
elif systemctl cat redis-server.service >/dev/null 2>&1; then
	redis_service=redis-server
	redis_conf=/etc/redis/redis.conf
else
	die "install redis-server (or valkey-server) first"
fi

# --- Secrets and settings ------------------------------------------------
install -d -m 750 "$ROSELA_ETC"
if [ ! -f "$ROSELA_ETC/rosela.env" ]; then
	[ -n "$domain" ] || die "the first installation needs --domain"
	runtime_password="$(secret 32)"
	data_key="$("$ROSELA_PREFIX/bin/roselactl" gen-key)"
	setup_token="$(secret 24)"
	umask 077
	cat >"$ROSELA_ETC/rosela.env" <<EOF
# Rosela settings for the API, worker and roselactl. Keep this file private.
ROSELA_DOMAIN="$domain"
ROSELA__DATABASE__URL="postgres://rosela_api:$runtime_password@127.0.0.1:5432/rosela"
ROSELA__REDIS__URL="redis://127.0.0.1:6379"
# Encrypts sensitive columns. Losing it makes that data unreadable: keep a
# copy outside this server.
ROSELA__SECURITY__DATA_KEY="$data_key"
# Needed once, to create the first administrator.
ROSELA__SECURITY__SETUP_TOKEN="$setup_token"
ROSELA__SERVER__BIND="127.0.0.1:8080"
ROSELA__SERVER__TRUST_PROXY_HEADERS="true"
ROSELA__SERVER__ALLOWED_ORIGINS="[tauri://localhost, http://tauri.localhost, https://tauri.localhost]"
ROSELA__PASSKEY__RP_ID="$domain"
ROSELA__PASSKEY__ORIGIN="https://$domain"
# Single sign-on stays off while the issuer is empty.
ROSELA__OIDC__ISSUER=""
ROSELA__OIDC__CLIENT_ID=""
ROSELA__OIDC__CLIENT_SECRET=""
ROSELA__OIDC__REDIRECT_URL="https://$domain/api/v1/auth/oidc/callback"
ROSELA__OIDC__LABEL="SSO"
# Where opt-in registry messages go; nothing is sent while it is empty.
ROSELA__TELEMETRY__REGISTRY_URL=""
RUST_LOG="info"
EOF
	cat >"$ROSELA_ETC/owner.env" <<EOF
# Schema owner, used only by migrations and roselactl. Keep this file private.
ROSELA__DATABASE__MIGRATION_URL="postgres://rosela:$(secret 32)@127.0.0.1:5432/rosela"
ROSELA__DATABASE__RUNTIME_ROLE="rosela_api"
ROSELA__DATABASE__RUNTIME_PASSWORD="$runtime_password"
EOF
	cat >"$ROSELA_ETC/backup.env" <<EOF
# pgBackRest settings; install.sh writes $PGBACKREST_CONF from them.
# The passphrase encrypts every backup: without it no backup can be
# restored. Keep a copy outside this server.
ROSELA_BACKUP_PASSPHRASE="$(openssl rand -base64 48 | tr -d '\n')"
ROSELA_BACKUP_PATH="${backup_dir:-/var/backups/rosela}"
ROSELA_BACKUP_KEEP_FULL="4"
# Off-site copy in S3-compatible storage instead of a local disk.
ROSELA_BACKUP_S3_BUCKET=""
ROSELA_BACKUP_S3_ENDPOINT=""
ROSELA_BACKUP_S3_REGION=""
ROSELA_BACKUP_S3_KEY=""
ROSELA_BACKUP_S3_SECRET=""
EOF
	umask 022
	created=yes
else
	created=no
	[ -z "$domain" ] || grep -q "^ROSELA_DOMAIN=\"$domain\"" "$ROSELA_ETC/rosela.env" ||
		echo "Note: --domain is ignored; the domain is set in $ROSELA_ETC/rosela.env."
fi
chmod 600 "$ROSELA_ETC"/*.env
domain="$(sed -n 's/^ROSELA_DOMAIN="\(.*\)"$/\1/p' "$ROSELA_ETC/rosela.env")"
printf 'ORIGIN="https://%s"\n' "$domain" >"$ROSELA_ETC/web.env"
chmod 600 "$ROSELA_ETC/web.env"

# --- PostgreSQL --------------------------------------------------------------
systemctl enable --now postgresql >/dev/null
wait_for_postgres
psql_su() { runuser -u postgres -- psql -X -q -v ON_ERROR_STOP=1 "$@"; }
owner_password="$(sed -n 's|^ROSELA__DATABASE__MIGRATION_URL="postgres://rosela:\([^@]*\)@.*|\1|p' "$ROSELA_ETC/owner.env")"
if [ "$(psql_su -Atc "SELECT 1 FROM pg_roles WHERE rolname = 'rosela'")" != 1 ]; then
	echo "Creating the database owner rosela..."
	psql_su -v pw="$owner_password" <<'SQL'
CREATE ROLE rosela LOGIN CREATEROLE PASSWORD :'pw';
SQL
elif [ "$created" = yes ]; then
	die "PostgreSQL already has a role named rosela; give it the password in $ROSELA_ETC/owner.env or drop it"
fi
if [ "$(psql_su -Atc "SELECT 1 FROM pg_database WHERE datname = 'rosela'")" != 1 ]; then
	psql_su -c "CREATE DATABASE rosela OWNER rosela ENCODING 'UTF8' TEMPLATE template0"
fi

# --- Backups -----------------------------------------------------------------
data_dir="$(psql_su -Atc 'SHOW data_directory')"
(
	load_env "$ROSELA_ETC/backup.env"
	install -d -o postgres -g postgres -m 700 /etc/pgbackrest /var/lib/pgbackrest /var/log/pgbackrest
	[ -n "$ROSELA_BACKUP_S3_BUCKET" ] || install -d -o postgres -g postgres -m 700 "$ROSELA_BACKUP_PATH"
	PGBACKREST_CONFIG="$PGBACKREST_CONF" PGDATA="$data_dir" POSTGRES_USER=postgres POSTGRES_DB=rosela \
		sh "$here/../postgres/rosela-pgbackrest.sh" write-config
	chown postgres:postgres "$PGBACKREST_CONF"
	chmod 600 "$PGBACKREST_CONF"
)
archive="pgbackrest --config=$PGBACKREST_CONF --stanza=rosela archive-push %p"
if [ "$(psql_su -Atc 'SHOW archive_command')" != "$archive" ] || [ "$(psql_su -Atc 'SHOW archive_mode')" != on ]; then
	echo "Turning on WAL archiving (restarts PostgreSQL)..."
	psql_su -v cmd="$archive" <<'SQL'
ALTER SYSTEM SET wal_level = 'replica';
ALTER SYSTEM SET archive_mode = 'on';
ALTER SYSTEM SET archive_command = :'cmd';
ALTER SYSTEM SET archive_timeout = '300';
SQL
	systemctl restart postgresql
	wait_for_postgres
fi
pgbr stanza-create >/dev/null
pgbr check >/dev/null

# --- Redis -------------------------------------------------------------------
# Sessions and rate limits survive a restart with the append-only file.
if [ -f "$redis_conf" ] && ! grep -q '^appendonly yes' "$redis_conf"; then
	sed -i 's/^appendonly no/appendonly yes/' "$redis_conf"
	grep -q '^appendonly yes' "$redis_conf" || echo 'appendonly yes' >>"$redis_conf"
	systemctl restart "$redis_service"
fi
systemctl enable --now "$redis_service" >/dev/null

# --- Rosela services ---------------------------------------------------------
systemctl enable rosela.target rosela-api.service rosela-worker.service rosela-web.service >/dev/null
systemctl enable --now rosela-backup.timer >/dev/null
# The update button. An administrator who turned it off keeps it off.
[ "$created" = no ] || systemctl enable --now rosela-updater.service >/dev/null
systemctl restart rosela.target
if ! pgbr info --output=json | grep -q '"label"'; then
	echo "Taking the first full backup..."
	systemctl start rosela-backup.service
fi

# --- Caddy -------------------------------------------------------------------
if [ -f /etc/caddy/Caddyfile ] && ! grep -q 'rosela' /etc/caddy/Caddyfile; then
	cp /etc/caddy/Caddyfile /etc/caddy/Caddyfile.before-rosela
fi
install -m 644 "$repo/infra/Caddyfile" /etc/caddy/Caddyfile
install -d /etc/systemd/system/caddy.service.d
cat >/etc/systemd/system/caddy.service.d/rosela.conf <<EOF
[Service]
Environment=ROSELA_DOMAIN=$domain ROSELA_API=127.0.0.1:8080 ROSELA_WEB=127.0.0.1:3000
EOF
systemctl daemon-reload
systemctl enable caddy >/dev/null
systemctl restart caddy

echo
echo "Rosela is running at https://$domain"
if [ "$created" = yes ]; then
	echo
	echo "Copy these to a safe place outside this server now:"
	echo "  data key:          $ROSELA_ETC/rosela.env (ROSELA__SECURITY__DATA_KEY)"
	echo "  backup passphrase: $ROSELA_ETC/backup.env (ROSELA_BACKUP_PASSPHRASE)"
	echo "Create the first administrator with the setup token in"
	echo "  $ROSELA_ETC/rosela.env (ROSELA__SECURITY__SETUP_TOKEN)."
fi
