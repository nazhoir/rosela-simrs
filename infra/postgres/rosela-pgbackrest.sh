#!/bin/sh
# SPDX-License-Identifier: AGPL-3.0-or-later
# Writes /etc/pgbackrest/pgbackrest.conf from ROSELA_BACKUP_* variables, then
# runs pgbackrest with the given arguments. Used by PostgreSQL's
# archive_command, the backup loop and restores.
set -eu

: "${ROSELA_BACKUP_PASSPHRASE:?set ROSELA_BACKUP_PASSPHRASE (openssl rand -base64 48)}"
conf="${PGBACKREST_CONFIG:-/etc/pgbackrest/pgbackrest.conf}"
umask 077
{
	echo "[global]"
	echo "repo1-cipher-type=aes-256-cbc"
	echo "repo1-cipher-pass=${ROSELA_BACKUP_PASSPHRASE}"
	echo "repo1-retention-full=${ROSELA_BACKUP_KEEP_FULL:-4}"
	echo "repo1-retention-full-type=count"
	echo "start-fast=y"
	echo "compress-type=zst"
	echo "log-level-console=info"
	echo "log-level-file=off"
	if [ -n "${ROSELA_BACKUP_S3_BUCKET:-}" ]; then
		# Off-site copy in S3-compatible storage (MinIO, Wasabi, AWS, ...).
		echo "repo1-type=s3"
		echo "repo1-path=${ROSELA_BACKUP_S3_PATH:-/rosela}"
		echo "repo1-s3-bucket=${ROSELA_BACKUP_S3_BUCKET}"
		echo "repo1-s3-endpoint=${ROSELA_BACKUP_S3_ENDPOINT:?set ROSELA_BACKUP_S3_ENDPOINT}"
		echo "repo1-s3-region=${ROSELA_BACKUP_S3_REGION:-us-east-1}"
		echo "repo1-s3-key=${ROSELA_BACKUP_S3_KEY:?set ROSELA_BACKUP_S3_KEY}"
		echo "repo1-s3-key-secret=${ROSELA_BACKUP_S3_SECRET:?set ROSELA_BACKUP_S3_SECRET}"
		echo "repo1-s3-uri-style=${ROSELA_BACKUP_S3_URI_STYLE:-path}"
	else
		# A local disk; mount a second disk or a NAS share here.
		echo "repo1-path=${ROSELA_BACKUP_PATH:-/backups}"
	fi
	echo ""
	echo "[rosela]"
	echo "pg1-path=${PGDATA:-/var/lib/postgresql/data}"
	echo "pg1-socket-path=${ROSELA_PG_SOCKET:-/var/run/postgresql}"
	echo "pg1-port=${PGPORT:-5432}"
	echo "pg1-user=${POSTGRES_USER:-rosela}"
	echo "pg1-database=${POSTGRES_DB:-rosela}"
} >"$conf.$$"
mv "$conf.$$" "$conf"
if [ "$(id -u)" = 0 ]; then chown postgres:postgres "$conf"; fi
# `write-config` only writes the file: PostgreSQL's restore_command after a
# restore calls plain `pgbackrest`, which reads it.
[ "${1:-}" = "write-config" ] && exit 0
exec pgbackrest --config="$conf" --stanza=rosela "$@"
