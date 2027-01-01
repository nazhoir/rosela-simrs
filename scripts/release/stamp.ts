// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * Writes the version of a tag into the desktop app's Tauri configuration,
 * in the release workflow only (the change is not committed):
 *
 *   bun scripts/release/stamp.ts v0.2.0-beta.1   # prints 0.2.0-beta.1
 *
 * The server side takes its version from ROSELA_RELEASE_VERSION when it is
 * compiled; Tauri reads it from `tauri.conf.json`.
 */
import { join } from 'node:path';

const SEMVER = /^(\d+)\.(\d+)\.(\d+)(?:-([0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*))?$/;

/** The version of a release tag, without its `v`. */
export function versionOf(tag: string): string {
	const version = tag.replace(/^v/, '');
	if (!SEMVER.test(version))
		throw new Error(`${tag} is not a version such as v0.2.0 or v0.2.0-beta.1`);
	return version;
}

/**
 * The version in the Windows MSI. Windows Installer knows numbers only, so
 * `0.2.0-beta.3` becomes `0.2.0.3`; it compares just the first three, and
 * the installer replaces a build with the same three.
 */
export function msiVersion(version: string): string {
	const [, major, minor, patch, pre] = SEMVER.exec(version)!;
	const n = Number(pre?.split('.').findLast((p) => /^\d+$/.test(p)) ?? 0);
	const core = `${major}.${minor}.${patch}`;
	return n ? `${core}.${Math.min(n, 65535)}` : core;
}

if (import.meta.main) {
	const version = versionOf(process.argv[2] ?? '');
	const file = join(import.meta.dir, '../../apps/desktop/src-tauri/tauri.conf.json');
	const config = await Bun.file(file).json();
	config.version = version;
	config.bundle.windows = {
		...config.bundle.windows,
		wix: { ...config.bundle.windows?.wix, version: msiVersion(version) }
	};
	await Bun.write(file, JSON.stringify(config, null, '\t') + '\n');
	console.log(version);
}
