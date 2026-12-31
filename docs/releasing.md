# Releasing

Pushing a tag that starts with `v` runs `.github/workflows/release.yml`. It builds the server
images (`rosela-api`, `rosela-web`, `rosela-postgres`) for GHCR and the desktop installers for
Linux, Windows and macOS, and attaches the installers to a GitHub release for that tag. What it
does with the release and the images depends on the kind of tag.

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

## Notes

- The desktop installers carry the version in `apps/desktop/src-tauri/tauri.conf.json`, not the
  tag. Windows MSI only accepts a numeric pre-release part (`0.4.0-1`), so keep that file on a
  plain version, or a numeric suffix, when tagging a beta.
- The desktop app has no auto-updater yet. When one is added, its update feed must be read from
  the latest stable release (`releases/latest/download/latest.json`), which never includes a
  pre-release, so stable users are not offered beta builds.
- A beta that turns out broken: fix it on `main` and make the next beta (`v0.4.0-beta.2`) rather than
  reusing the tag, so testers can tell the builds apart.
- A tag that has to be redone: delete the release and the tag on GitHub, then tag again. Image
  tags in GHCR are overwritten by the new run. Re-running a failed run uses the workflow as it was
  at the tagged commit, so after a fix to this workflow, tag a commit that has the fix.
