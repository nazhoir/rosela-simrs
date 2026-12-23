# SPDX-License-Identifier: AGPL-3.0-or-later
# PostgreSQL with pgBackRest for continuous WAL archiving, scheduled
# backups and point-in-time restore. Debian based: switching an existing
# Alpine data directory to this image needs `REINDEX DATABASE rosela`
# because the C library's collation rules differ.
FROM postgres:17-bookworm
RUN apt-get update \
    && apt-get install -y --no-install-recommends pgbackrest ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && install -d -o postgres -g postgres -m 700 \
        /etc/pgbackrest /var/log/pgbackrest /var/lib/pgbackrest /backups
COPY --chmod=755 infra/postgres/rosela-pgbackrest.sh /usr/local/bin/rosela-pgbackrest
COPY --chmod=755 infra/postgres/backup-loop.sh /usr/local/bin/rosela-backup-loop
COPY --chmod=755 infra/postgres/restore.sh /usr/local/bin/rosela-restore
COPY --chmod=755 infra/postgres/start-postgres.sh /usr/local/bin/rosela-start-postgres
ENTRYPOINT ["rosela-start-postgres"]
