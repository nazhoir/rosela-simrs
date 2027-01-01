// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * Makes a published release reachable for installations:
 *
 *  1. with ROSELA_RELEASES_REPO set to another (public) repository, copies
 *     the release and its files there, because nobody can download from the
 *     releases of a private repository without signing in;
 *  2. puts its signed manifest in the rolling release `channel-beta`, which
 *     installations of a test build follow, unless that one is newer.
 *
 *   bun scripts/release/publish.ts v0.2.0-beta.1
 *
 * Uses `gh`: GH_TOKEN reads this repository, and ROSELA_RELEASES_TOKEN (or
 * GH_TOKEN) writes to the repository with the releases.
 */
import { $, semver } from 'bun';
import { mkdtemp, readdir, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const CHANNEL = 'channel-beta';
const MANIFEST = ['latest.json', 'latest.json.sig'];

/** Whether the channel, now at `current`, should move to `version`. */
export function isNewer(version: string, current: string | null): boolean {
	return current === null || semver.order(version, current) > 0;
}

async function main(tag: string) {
	const source = process.env.GITHUB_REPOSITORY!;
	const target = process.env.ROSELA_RELEASES_REPO || source;
	const write = {
		...process.env,
		GH_TOKEN: process.env.ROSELA_RELEASES_TOKEN || process.env.GH_TOKEN
	};
	const dir = await mkdtemp(join(tmpdir(), 'rosela-publish-'));
	try {
		const files = join(dir, 'files');
		await $`gh release download ${tag} --repo ${source} --dir ${files}`;
		const names = await readdir(files);
		if (!MANIFEST.every((f) => names.includes(f))) {
			console.log(`${tag} has no signed manifest (yet): nothing to publish to installations.`);
			return;
		}
		const info =
			(await $`gh release view ${tag} --repo ${source} --json name,body,isDraft,isPrerelease`.json()) as {
				name: string;
				body: string;
				isDraft: boolean;
				isPrerelease: boolean;
			};
		if (info.isDraft) throw new Error(`${tag} is still a draft`);

		if (target !== source) {
			const kind = info.isPrerelease ? ['--prerelease', '--latest=false'] : [];
			await Bun.write(join(dir, 'notes.md'), info.body);
			const exists = await $`gh release view ${tag} --repo ${target}`.env(write).quiet().nothrow();
			if (exists.exitCode !== 0) {
				// A draft until every file is there, so no one sees half a release.
				await $`gh release create ${tag} --repo ${target} --title ${info.name} --notes-file ${join(dir, 'notes.md')} --draft ${kind}`.env(
					write
				);
			}
			await $`gh release upload ${tag} --repo ${target} --clobber ${names.map((n) => join(files, n))}`.env(
				write
			);
			await $`gh release edit ${tag} --repo ${target} --draft=false ${kind}`.env(write);
			console.log(`${tag} copied to ${target}.`);
		}

		const channel = join(dir, 'channel');
		const found =
			await $`gh release download ${CHANNEL} --repo ${target} --pattern latest.json --dir ${channel}`
				.env(write)
				.quiet()
				.nothrow();
		const current =
			found.exitCode === 0
				? ((await Bun.file(join(channel, 'latest.json')).json()) as { version: string }).version
				: null;
		const { version } = (await Bun.file(join(files, 'latest.json')).json()) as { version: string };
		if (!isNewer(version, current)) {
			console.log(`${CHANNEL} stays at ${current}.`);
			return;
		}
		const made = await $`gh release view ${CHANNEL} --repo ${target}`.env(write).quiet().nothrow();
		if (made.exitCode !== 0) {
			await $`gh release create ${CHANNEL} --repo ${target} --prerelease --latest=false --title ${'Update channel for test builds'} --notes ${'Points installations of a test build to the newest release. Made by the release workflow; do not delete.'}`.env(
				write
			);
		}
		await $`gh release upload ${CHANNEL} --repo ${target} --clobber ${MANIFEST.map((f) => join(files, f))}`.env(
			write
		);
		console.log(`${CHANNEL} now points to ${version}.`);
	} finally {
		await rm(dir, { recursive: true, force: true });
	}
}

if (import.meta.main) {
	const tag = process.argv[2];
	if (!tag?.startsWith('v')) throw new Error('give the tag, for example v0.2.0');
	await main(tag);
}
