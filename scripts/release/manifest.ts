// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * The signed description of a release (`latest.json`, read by
 * `crates/release`): signs every desktop installer, lists the installers,
 * the server images and the server packages, and signs the result.
 *
 *   bun scripts/release/manifest.ts --version 0.2.0 --base https://…/releases \
 *     --assets <dir with the release's files> --digests <dir with one file per image>
 *
 * The signing key comes from TAURI_SIGNING_PRIVATE_KEY and
 * TAURI_SIGNING_PRIVATE_KEY_PASSWORD. Only this step sees it: the jobs that
 * build, with all their dependencies, do not.
 */
import { $, CryptoHasher } from 'bun';
import { readdir } from 'node:fs/promises';
import { join } from 'node:path';
import { parseArgs } from 'node:util';

const root = new URL('../..', import.meta.url).pathname;

/** Tauri's updater targets for an installer, by its file name. */
export function targetsOf(file: string, version: string): string[] {
	// An installer of another version in the folder is not part of this release.
	if (!file.startsWith('Rosela-SIMRS') || !file.includes(version)) return [];
	if (file.endsWith('_amd64.AppImage')) return ['linux-x86_64-appimage', 'linux-x86_64'];
	if (file.endsWith('_amd64.deb')) return ['linux-x86_64-deb'];
	if (file.endsWith('.x86_64.rpm')) return ['linux-x86_64-rpm'];
	if (file.endsWith('_x64-setup.exe')) return ['windows-x86_64-nsis', 'windows-x86_64'];
	if (/_x64(_[A-Za-z-]+)?\.msi$/.test(file)) return ['windows-x86_64-msi'];
	if (file.endsWith('_aarch64.app.tar.gz')) return ['darwin-aarch64-app', 'darwin-aarch64'];
	if (file.endsWith('_x64.app.tar.gz')) return ['darwin-x86_64-app', 'darwin-x86_64'];
	return [];
}

type Described = { url: string; sha256: string; size: number };

export type Manifest = {
	version: string;
	pub_date: string;
	platforms: Record<string, { url: string; signature: string }>;
	server: {
		update_from?: string;
		images: Record<string, string>;
		compose: Described;
		native: Record<string, Described>;
	};
};

const IMAGES = ['rosela-api', 'rosela-web', 'rosela-postgres', 'rosela-updater'];

export async function buildManifest(o: {
	version: string;
	/** Address of the releases, without a trailing slash. */
	base: string;
	assets: string;
	digests: string;
	updateFrom: string | null;
	now: Date;
	sign: (path: string) => Promise<string>;
}): Promise<Manifest> {
	const files = (await readdir(o.assets)).sort();
	const url = (file: string) => `${o.base}/download/v${o.version}/${encodeURIComponent(file)}`;
	const describe = async (file: string): Promise<Described> => {
		if (!files.includes(file)) throw new Error(`${file} is missing from ${o.assets}`);
		const f = Bun.file(join(o.assets, file));
		const hash = new CryptoHasher('sha256');
		for await (const chunk of f.stream()) hash.update(chunk);
		return { url: url(file), sha256: hash.digest('hex'), size: f.size };
	};

	const platforms: Manifest['platforms'] = {};
	for (const file of files) {
		const targets = targetsOf(file, o.version);
		if (!targets.length) continue;
		const signature = await o.sign(join(o.assets, file));
		for (const target of targets) platforms[target] = { url: url(file), signature };
	}

	const images: Record<string, string> = {};
	for (const name of IMAGES) {
		const digest = (await Bun.file(join(o.digests, name)).text()).trim();
		if (!/^sha256:[0-9a-f]{64}$/.test(digest)) throw new Error(`bad digest for ${name}: ${digest}`);
		images[name] = digest;
	}
	return {
		version: o.version,
		pub_date: o.now.toISOString(),
		platforms,
		server: {
			...(o.updateFrom ? { update_from: o.updateFrom } : {}),
			images,
			compose: await describe(`rosela-compose-${o.version}.tar.gz`),
			native: { x86_64: await describe(`rosela-server-${o.version}-linux-x86_64.tar.gz`) }
		}
	};
}

/** Signs a file with the release key; the version is part of the signature. */
async function tauriSign(path: string, version: string): Promise<string> {
	await $`bunx tauri signer sign --app-version ${version} ${path}`
		.cwd(join(root, 'apps/desktop'))
		.quiet();
	return (await Bun.file(`${path}.sig`).text()).trim();
}

if (import.meta.main) {
	const { values: v } = parseArgs({
		options: {
			version: { type: 'string' },
			base: { type: 'string' },
			assets: { type: 'string' },
			digests: { type: 'string' }
		}
	});
	if (!v.version || !v.base || !v.assets || !v.digests)
		throw new Error('give --version, --base, --assets and --digests');
	const version = v.version;
	const { update_from } = await Bun.file(join(root, 'infra/release.json')).json();
	const manifest = await buildManifest({
		version,
		base: v.base.replace(/\/+$/, ''),
		assets: v.assets,
		digests: v.digests,
		updateFrom: update_from,
		now: new Date(),
		sign: (path) => tauriSign(path, version)
	});
	const out = join(v.assets, 'latest.json');
	await Bun.write(out, JSON.stringify(manifest, null, '\t') + '\n');
	await tauriSign(out, version);
	console.log(`${out}: ${Object.keys(manifest.platforms).join(', ') || 'no installers'}`);
}
