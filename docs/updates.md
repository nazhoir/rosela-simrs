# Updating from the app

**Pembaruan sistem** in the menu (`/settings/update`) updates a server to a newer release: it looks
for one, shows the release notes, asks when the server may stop, and follows the update to its end.
If the new version does not work, the old one comes back with the data as it was.

Releases have to be signed and public for this: see [releasing.md](releasing.md#the-release-key).
The scripts (`infra/upgrade.sh`, `infra/native/upgrade.sh`) keep working and need neither.

The same page updates [the desktop app](#the-desktop-app), and with it the server of the single-PC
mode.

## Who can do it

The permission `core.system.update`, which only the role _Admin sistem_ has. Because an update stops
every facility on the server, it has to be held in **each active facility**. Starting and calling
off are recorded in the audit log.

Everyone who is signed in sees when the server will stop, so they can save their work, and a button
to load the page again once the new version is up.

## What happens

| Step | Server | If it fails |
| --- | --- | --- |
| Download the release, check its signature, the server, the settings and the database | runs | nothing has changed |
| Wait for the chosen time | runs | can be called off |
| Differential backup | runs | nothing has changed |
| Stop (Caddy first, so nobody can start something that is then cut off) | away | goes back |
| Install the new files or images | away | goes back |
| Migrate the database | away | goes back |
| Start the new API and web app, and check that they answer with the new version | away | goes back |
| Start Caddy and the rest | runs | a warning: users are in, so nothing is undone |

Going back puts the old files or images in place. If the migration had changed the database, it is
also restored to the moment after the stop (point-in-time restore with pgBackRest). Nobody could
work in between, so no work is lost.

The work is done by a process of its own, not by the API that is being replaced. Its state is saved
before each step: after a power cut it goes on where it was within a minute of the server starting,
and users stay out until it is over.

## The update agent

The API has no rights on the host. It can only ask the update agent (`rosela-updater`), over a Unix
socket that no network reaches, for four things: status, look for a release, start the version that
was offered, call it off. The agent itself decides where releases come from and whether they are
genuine:

- the release's description (`latest.json`) has to carry a valid signature of the project's key,
  which is compiled into the agent, and name the version it was asked for;
- packages have to match the SHA-256 in it, and Rosela's images are pulled by the digest in it (Caddy
  and Valkey come from Docker Hub by their tag, as with `upgrade.sh`);
- only a newer version is installed, and only one that the agent has found itself.

So someone who takes over the API can at worst start the update that an admin could start too. The
agent does have full rights on the host (root, or Docker's socket), as `upgrade.sh` has when you run
it.

Looking for a release downloads two public files and sends nothing about the installation. It happens
when someone presses the button, never by itself.

### With Docker Compose

The service `updater` in `infra/compose.yaml`. It is part of a new installation. An existing one gets
it with one more update by hand:

```sh
git pull && infra/upgrade.sh
```

After that the files in `infra/` are replaced by each update, so a `git pull` is no longer needed (and
would complain about the changed files; `git checkout infra` first if you want to go back to it).

- **Your own changes** to the services belong in `infra/compose.override.yaml`, which updates leave
  alone. An edited `compose.yaml` is never overwritten: the update stops before it starts, with a
  message.
- An edited `Caddyfile` is kept, and the new one is put next to it as `Caddyfile.new`.
- Only `ROSELA_VERSION` changes in `.env`.
- Rootless Docker: set `ROSELA_DOCKER_SOCKET` in `.env` to its socket.
- To do without the button: `ROSELA_UPDATE_BUTTON=0` in `.env`, then `docker compose up -d`.

### Without Docker

The systemd service `rosela-updater`. `infra/native/install.sh` sets it up, and so does one more
`infra/native/upgrade.sh` on an existing installation. Updates use the package
`rosela-server-…-linux-x86_64.tar.gz` of the release, built on Ubuntu 22.04: other processors, or
systems with an older C library, are told so before anything stops.

- PostgreSQL has to serve Rosela alone. Going back restores the whole PostgreSQL server, so with
  another application's database on it the update is refused: use `infra/native/upgrade.sh`.
- An edited `/etc/caddy/Caddyfile` is kept, and the new one is put next to it as `Caddyfile.new`.
- To do without the button: `sudo systemctl disable --now rosela-updater`.

### A mirror or a build of your own

The agent reads `ROSELA_UPDATE_FEED` (the address of the releases) and `ROSELA_UPDATE_PUBLIC_KEY`
from `infra/.env`, or from `/etc/rosela/updater.env` without Docker. Both can only be set by whoever
administers the server.

## When it does not work

The page shows the reason and, under **Rincian teknis**, the end of the failed step's output. The
whole log:

```sh
docker compose exec updater cat /var/lib/rosela-updater/update.log   # Docker Compose
sudo cat /var/lib/rosela-updater/update.log                          # without Docker
```

**"versi lama belum bisa dikembalikan"** means that the update failed and going back did too. The
server stays closed, and nothing is deleted: the old files are in `work/saved/` of the agent's folder
(`/opt/rosela/update/saved/` without Docker) and the backups are where they always are. Read the log
for the step that failed, solve its cause (a full disk, most likely), then:

1. Put the old version back: with Docker, set the old `ROSELA_VERSION` in `infra/.env` and run
   `docker compose up -d postgres`; without Docker, run the old release's
   `infra/native/install.sh --files-only`.
2. Restore the database to the time in `restore_target` in `update.json` next to the log:
   `infra/restore.sh --target "…"`, or `sudo rosela-restore --target "…"`.
3. Start the rest: `docker compose up -d`, or without Docker

   ```sh
   sudo rm /etc/systemd/system/{caddy,rosela-worker}.service.d/rosela-update.conf
   sudo systemctl daemon-reload
   sudo systemctl start rosela.target caddy
   ```

## The desktop app

The page has a second card in the desktop app. What it updates to depends on how the app runs:

- **Connected to a server**, it moves to the server's version, never past it. When the server is
  newer, a notice says so after signing in. The app keeps working until then, and a server that is
  older than the app does too. Anyone who uses the computer can do this; the system may ask for
  permission to install.
- **Single-PC mode**: it moves to the newest release, which brings the server and the database changes
  inside it. Only for the role _Admin sistem_. The server is stopped and backed up first (the backup
  is in the list under **Data dan cadangan**).

The app reads the same signed description as the servers. Tauri's updater downloads the installer and
checks its signature, which covers the version too, and the installer has to be one that the signed
description lists. On Windows the installer runs by itself and starts the app again; a `.deb` or
`.rpm` asks for an administrator's password; an AppImage or a macOS app replaces itself, so it has to
be in a folder that the user can write to.

If a single-PC server does not start after an update, the app offers **Kembali ke versi …**: it
downloads the installer of the version before, puts the backup back and installs that version. This
needs the internet. By hand it is the same: install the old version, then restore the backup whose
time is just before the update.

## Versions of the apps

- **Browsers** get the new pages with the server; the notice offers to load the page again.
- **Kiosk, queue display and phone app** use version 1 of the API, which newer servers keep
  answering, so they go on working after the server was updated. They are not part of a release yet
  and are updated by whoever installed them.
