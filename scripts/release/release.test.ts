// SPDX-License-Identifier: AGPL-3.0-or-later
import { expect, test } from 'bun:test';
import { mkdtemp, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { buildManifest, targetsOf } from './manifest';
import { isNewer } from './publish';
import { msiVersion, versionOf } from './stamp';

test('installers are matched to the updater targets by their names', () => {
	const t = (file: string) => targetsOf(file, '0.2.0-beta.1');
	expect(t('Rosela-SIMRS_0.2.0-beta.1_amd64.AppImage')).toEqual([
		'linux-x86_64-appimage',
		'linux-x86_64'
	]);
	expect(t('Rosela-SIMRS_0.2.0-beta.1_amd64.deb')).toEqual(['linux-x86_64-deb']);
	expect(t('Rosela-SIMRS-0.2.0-beta.1-1.x86_64.rpm')).toEqual(['linux-x86_64-rpm']);
	expect(t('Rosela-SIMRS_0.2.0-beta.1_x64-setup.exe')[0]).toBe('windows-x86_64-nsis');
	expect(t('Rosela-SIMRS_0.2.0-beta.1_x64_en-US.msi')).toEqual(['windows-x86_64-msi']);
	expect(t('Rosela-SIMRS_0.2.0-beta.1_aarch64.app.tar.gz')[0]).toBe('darwin-aarch64-app');
	expect(t('Rosela-SIMRS_0.2.0-beta.1_aarch64.dmg')).toEqual([]);
	expect(t('Rosela-SIMRS_0.1.0_amd64.deb')).toEqual([]);
	expect(t('Rosela-SIMRS_0.2.0-beta.1_amd64.deb.sig')).toEqual([]);
});

test('a manifest lists installers, images and server packages', async () => {
	const dir = await mkdtemp(join(tmpdir(), 'rosela-release-'));
	try {
		const assets = join(dir, 'assets');
		const digests = join(dir, 'digests');
		const digest = `sha256:${'a'.repeat(64)}`;
		for (const i of ['rosela-api', 'rosela-web', 'rosela-postgres', 'rosela-updater'])
			await Bun.write(join(digests, i), `${digest}\n`);
		await Bun.write(join(assets, 'rosela-compose-0.2.0.tar.gz'), 'compose');
		await Bun.write(join(assets, 'Rosela-SIMRS_0.2.0_amd64.deb'), 'deb');
		const options = {
			version: '0.2.0',
			base: 'https://example.org/releases',
			assets,
			digests,
			updateFrom: '0.1.0',
			now: new Date('2027-01-15T02:00:00Z'),
			sign: async (path: string) => `signed:${path.split('/').pop()}`
		};
		await expect(buildManifest(options)).rejects.toThrow('rosela-server-0.2.0-linux-x86_64');
		await Bun.write(join(assets, 'rosela-server-0.2.0-linux-x86_64.tar.gz'), 'native');
		const m = await buildManifest(options);
		expect(m.platforms).toEqual({
			'linux-x86_64-deb': {
				url: 'https://example.org/releases/download/v0.2.0/Rosela-SIMRS_0.2.0_amd64.deb',
				signature: 'signed:Rosela-SIMRS_0.2.0_amd64.deb'
			}
		});
		expect(m.server.update_from).toBe('0.1.0');
		expect(m.server.images['rosela-api']).toBe(digest);
		expect(m.server.compose).toEqual({
			url: 'https://example.org/releases/download/v0.2.0/rosela-compose-0.2.0.tar.gz',
			sha256: new Bun.CryptoHasher('sha256').update('compose').digest('hex'),
			size: 7
		});
		await Bun.write(join(digests, 'rosela-web'), 'latest');
		await expect(buildManifest(options)).rejects.toThrow('bad digest for rosela-web');
	} finally {
		await rm(dir, { recursive: true });
	}
});

test('a channel only moves forward', () => {
	expect(isNewer('0.2.0', null)).toBe(true);
	expect(isNewer('0.2.0', '0.2.0-beta.9')).toBe(true);
	expect(isNewer('0.2.0-beta.10', '0.2.0-beta.9')).toBe(true);
	expect(isNewer('0.2.0-beta.9', '0.2.0-beta.9')).toBe(false);
	expect(isNewer('0.1.9', '0.2.0')).toBe(false);
});

test('versions come from tags, and Windows Installer gets numbers', () => {
	expect(versionOf('v0.2.0-beta.1')).toBe('0.2.0-beta.1');
	expect(() => versionOf('v0.2')).toThrow('is not a version');
	expect(() => versionOf('v0.2.0; echo')).toThrow('is not a version');
	expect(msiVersion('0.2.0')).toBe('0.2.0');
	expect(msiVersion('0.2.0-beta.3')).toBe('0.2.0.3');
	expect(msiVersion('0.2.0-rc')).toBe('0.2.0');
});
