// SPDX-License-Identifier: AGPL-3.0-or-later
/// <reference types="bun" />
import { expect, test } from 'bun:test';
import manifest from '../pack/manifest.json';
import { callPlan, callText, codeClips, nameClips, numberClips, type Lexicon } from './announce';
import { defaultClips, requiredClipIds } from './voice-clips';

const pack: Lexicon = {
	has: (id) => id in manifest.clips,
	aliases: manifest.aliases
};

test('numbers are said as Indonesian numbers', () => {
	expect(numberClips(0)).toEqual(['n0']);
	expect(numberClips(7)).toEqual(['n7']);
	expect(numberClips(10)).toEqual(['n10']);
	expect(numberClips(11)).toEqual(['n11']);
	expect(numberClips(15)).toEqual(['n5', 'n_belas']);
	expect(numberClips(20)).toEqual(['n2', 'n_puluh']);
	expect(numberClips(47)).toEqual(['n4', 'n_puluh', 'n7']);
	expect(numberClips(100)).toEqual(['n_seratus']);
	expect(numberClips(111)).toEqual(['n_seratus', 'n11']);
	expect(numberClips(305)).toEqual(['n3', 'n_ratus', 'n5']);
	expect(numberClips(1000)).toEqual(['n_seribu']);
	expect(numberClips(2019)).toEqual(['n2', 'n_ribu', 'n9', 'n_belas']);
	expect(numberClips(12345)).toEqual(['n1', 'n2', 'n3', 'n4', 'n5']);
});

test('queue codes spell the letters and say the number', () => {
	expect(codeClips('PD-015')).toEqual(['letter_p', 'letter_d', 'n5', 'n_belas']);
	expect(codeClips('A-000')).toEqual(['letter_a', 'n0']);
});

test('unit names use the longest known phrase, numbers and spelled capitals', () => {
	expect(nameClips('Poli Penyakit Dalam', pack)).toEqual(['w_poli', 'w_penyakit_dalam']);
	expect(nameClips('Loket 2', pack)).toEqual(['w_loket', 'n2']);
	// A service counter call: the unit, then its counter.
	expect(nameClips('Kasir Loket 2', pack)).toEqual(['w_kasir', 'w_loket', 'n2']);
	expect(nameClips('Laboratorium Loket 1', pack)).toEqual(['w_laboratorium', 'w_loket', 'n1']);
	expect(nameClips('Poli THT', pack)).toEqual(['w_poli', 'letter_t', 'letter_h', 'letter_t']);
	expect(nameClips('POLI ORTHOPEDI', pack)).toEqual(['w_poli', 'w_ortopedi']);
	expect(nameClips('Poli Gigi & Mulut', pack)).toEqual(['w_poli', 'w_gigi', 'w_mulut']);
	expect(nameClips('Ruang Melati', pack)).toBeNull();
	expect(nameClips('', pack)).toBeNull();
});

test('a call starts with the chime and names the destination', () => {
	expect(callPlan('PD-015', 'Poli Penyakit Dalam', pack)).toEqual([
		{ chime: true },
		{ clip: 'call_number' },
		{ clip: 'letter_p' },
		{ clip: 'letter_d' },
		{ clip: 'n5' },
		{ clip: 'n_belas' },
		{ pause: 0.35 },
		{ clip: 'call_go_to' },
		{ clip: 'w_poli' },
		{ clip: 'w_penyakit_dalam' }
	]);
});

test('an unknown unit name is said by the device voice, or points to the screen', () => {
	expect(callPlan('X-3', 'Ruang Melati', pack, true).slice(-2)).toEqual([
		{ clip: 'call_go_to' },
		{ speech: 'Ruang Melati' }
	]);
	expect(callPlan('X-3', 'Ruang Melati', pack, false).at(-1)).toEqual({
		clip: 'call_go_to_screen'
	});
});

test('the text fallback reads the same way', () => {
	expect(callText('PD-015', 'Poli Penyakit Dalam')).toBe(
		'Nomor antrean pe de lima belas, silakan ke Poli Penyakit Dalam'
	);
});

test('the shipped pack has every clip, each inside the audio', () => {
	const ids = Object.keys(manifest.clips);
	expect(ids).toEqual(expect.arrayContaining(requiredClipIds()));
	expect(ids).toEqual(expect.arrayContaining(Object.keys(defaultClips())));
	let end = 0;
	for (const [start, duration] of Object.values(manifest.clips)) {
		expect(start).toBeGreaterThanOrEqual(end);
		expect(duration).toBeGreaterThan(0.1);
		end = start + duration;
	}
});
