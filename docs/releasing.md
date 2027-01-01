# Releasing

Pushing a tag that starts with `v` runs `.github/workflows/release.yml`. It builds the server
images (`rosela-api`, `rosela-web`, `rosela-postgres`, `rosela-updater`) for GHCR and the desktop installers for
Linux, Windows and macOS, and attaches the installers to a GitHub release for that tag. What it
does with the release and the images depends on the kind of tag. The tag's version is stamped into
everything that is built: the API, `roselactl`, the web app and the desktop app.

The run also attaches what servers and installed apps update themselves from: the server package
without Docker (`rosela-server-...-linux-x86_64.tar.gz`), the files of the Compose installation
(`rosela-compose-...tar.gz`) and, once the release key is set up, the signed description of the
release (`latest.json` and `latest.json.sig`). What installations do with them is in
[updates.md](updates.md). See [The release key](#the-release-key) below.

| Tag | GitHub release | Release notes | Image tags |
| --- | --- | --- | --- |
| Stable: `v0.4.0` | Draft, published by a maintainer | Generated from the merged pull requests, as a starting point to edit | `:v0.4.0` and `:latest` |
| Pre-release: `v0.4.0-beta.1`, `v0.4.0-rc.1`, `v0.4.0-alpha.1` | Published at once, marked **Pre-release**, never marked latest | Generated from the merged pull requests; no hand-written notes needed | `:v0.4.0-beta.1` only |

A tag is a pre-release when it has a hyphen after the version, as in SemVer. Use `-alpha.N`,
`-beta.N` or `-rc.N` so the tags sort as expected.

## Test builds (beta)

```sh
git checkout main && git pull
git tag -a v0.4.0-beta.1 -m "v0.4.0-beta.1"
git push origin v0.4.0-beta.1
```

What this does not change:

- `latest` keeps pointing at the last stable release, so a server with `ROSELA_VERSION=latest`
  (the default in `infra/.env.example`) is not moved to the beta by `infra/upgrade.sh`.
- The repository's "Latest release" on GitHub stays the last stable release.
- The registry answers update checks with `REGISTRY_LATEST_VERSION`, which is set by hand, so
  installations are not told about a beta.

To try a beta on a test server, set `ROSELA_VERSION=v0.4.0-beta.1` in its `infra/.env` and run
`infra/upgrade.sh`. A database that a beta migrated cannot go back to an older release
(`roselactl upgrade` refuses it), so do not point a production server at a beta.

### From the Releases page

A beta can also be made on GitHub under **Releases > Draft a new release**: choose a new tag such
as `v0.4.0-beta.1` on `main`, tick **Set as a pre-release**, and publish. Publishing pushes the tag,
which runs the workflow; it finds that release, keeps its title and notes (or the generated ones,
if you pressed **Generate release notes**), makes sure it is marked as a pre-release and attaches
the installers to it. A release saved as a draft there runs nothing until it is published.

## Stable releases

```sh
git tag -a v0.4.0 -m "v0.4.0"
git push origin v0.4.0
```

When the workflow finishes, open the draft under **Releases**, edit the generated notes and
publish it. The images are already tagged `:v0.4.0` and `:latest` by then.

## The release key

Installations only install a release that carries the project's signature. This needs one key
pair, made once by the person who owns the project, on their own computer:

```sh
cd apps/desktop
bunx tauri signer generate -w ~/rosela-release.key   # asks for a password
```

Keep `rosela-release.key` and its password somewhere safe, with a copy in a second place. **If
they are lost, no installation can be updated with the button any more**: every one has to be
updated by hand to a build with a new key. Anyone who has both can make an update that every
installation accepts, so never commit them or send them to anyone.

On GitHub, under **Settings > Secrets and variables > Actions**:

| Kind | Name | Value |
| --- | --- | --- |
| Secret | `TAURI_SIGNING_PRIVATE_KEY` | The contents of `rosela-release.key` |
| Secret | `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` | Its password |
| Variable | `ROSELA_UPDATE_PUBLIC_KEY` | The contents of `rosela-release.key.pub` |

The public key is compiled into the builds, so a release made before these were set cannot
update itself; the first one made afterwards has to be installed by hand.

Only the `sign` job of the release workflow reads the secrets. It signs each desktop installer and
`latest.json`, which lists the installers, the image digests and the checksums of the server
packages, and checks the result against the public key before uploading it. Without the key the
workflow publishes the release as before, with a warning.

### Where installations download from

An installation downloads without signing in, so releases and images have to be public:

- **Releases.** Either this repository is public, or the releases are copied to another, public
  repository: create one with at least a README, set the variable `ROSELA_RELEASES_REPO` to its
  name (`owner/name`), and the secret `ROSELA_RELEASES_TOKEN` to a fine-grained token with
  **Contents: read and write** on that repository only. The source stays private that way; only the
  release notes and the installers are copied.
- **Images** (Docker installations). On GitHub, open each package (`rosela-api`, `rosela-web`,
  `rosela-postgres`, `rosela-updater`) and set its visibility to public under **Package settings**. Packages stay
  private otherwise, even when the repository is public.

### Who gets which release

There is no setting for this. A stable installation is only offered stable releases
(`releases/latest`, which GitHub moves when a draft is published). An installation of a test build
is offered the next test build or stable release, whichever is newest, through a rolling
pre-release named `channel-beta` that the workflow makes and moves.

A release that needs steps by hand on a server (a new major version of PostgreSQL, for example)
sets `update_from` in `infra/release.json` to the oldest version that can move to it with the button.
Older ones are then told to read the release notes instead. Set it back to `null` once it no longer
applies.

## Notes

- Windows Installer (`.msi`) only knows numbers, so `v0.4.0-beta.3` is version `0.4.0.3` there. The app
  itself and every other installer carry the full version.
- A beta that turns out broken: fix it on `main` and make the next beta (`v0.4.0-beta.2`) rather than
  reusing the tag, so testers can tell the builds apart.
- A tag that has to be redone: delete the release and the tag on GitHub, then tag again. Image
  tags in GHCR are overwritten by the new run. Re-running a failed run uses the workflow as it was
  at the tagged commit, so after a fix to this workflow, tag a commit that has the fix.
