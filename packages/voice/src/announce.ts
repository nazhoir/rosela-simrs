// SPDX-License-Identifier: AGPL-3.0-or-later
// What the queue display says for a call: "Nomor antrean P D lima belas,
// silakan ke Poli Penyakit Dalam". The call is planned as a list of short
// clips from the voice pack (see voice-clips.ts), so the same few clips say
// every number. Pure functions only; playing is in voice.ts.
import { LETTERS, NUMBERS } from './voice-clips.js';

/** One step of a spoken call. */
export type Segment = { clip: string } | { pause: number } | { speech: string } | { chime: true };

/** What a voice pack offers to the planner. */
export type Lexicon = {
	has(id: string): boolean;
	/** Other spellings of a word, for example "orthopedi" for "ortopedi". */
	aliases?: Record<string, string>;
};

/** Pause between the number and the destination, in seconds. */
const COMMA = 0.35;
/** Longest phrase, in words, that a single clip may cover. */
const MAX_PHRASE = 3;

/**
 * The number clips of `n` as it is said in Indonesian: 15 is "lima belas",
 * 120 "seratus dua puluh". Numbers from 10 000 up are read digit by digit.
 */
export function numberClips(n: number): string[] {
	if (!Number.isInteger(n) || n < 0) return [];
	if (n >= 10_000) return [...String(n)].map((d) => `n${d}`);
	if (n < 12) return [`n${n}`];
	if (n < 20) return [`n${n - 10}`, 'n_belas'];
	if (n < 100) {
		const rest = n % 10;
		return [`n${Math.floor(n / 10)}`, 'n_puluh', ...(rest ? numberClips(rest) : [])];
	}
	if (n < 1000) {
		const hundreds = Math.floor(n / 100);
		const rest = n % 100;
		const head = hundreds === 1 ? ['n_seratus'] : [`n${hundreds}`, 'n_ratus'];
		return [...head, ...(rest ? numberClips(rest) : [])];
	}
	const thousands = Math.floor(n / 1000);
	const rest = n % 1000;
	const head = thousands === 1 ? ['n_seribu'] : [`n${thousands}`, 'n_ribu'];
	return [...head, ...(rest ? numberClips(rest) : [])];
}

function letterClips(run: string): string[] {
	return [...run.toLowerCase()].map((l) => `letter_${l}`);
}

/** The clips of a queue code: letters spelled out, digits as a number. */
export function codeClips(queueCode: string): string[] {
	const out: string[] = [];
	for (const run of queueCode.match(/[A-Za-z]+|\d+/g) ?? []) {
		out.push(...(/\d/.test(run) ? numberClips(Number(run)) : letterClips(run)));
	}
	return out;
}

/**
 * The clips that say a unit name, or null when the pack cannot say all of
 * it. Known words and phrases come first (the longest that fits), then
 * numbers ("Loket 2"), then short capitals spelled out ("THT", "KIA").
 */
export function nameClips(unitName: string, lexicon: Lexicon): string[] | null {
	const words = unitName.match(/\p{L}+|\d+/gu) ?? [];
	if (words.length === 0) return null;
	const lower = words.map((w) => {
		const l = w.toLowerCase();
		return lexicon.aliases?.[l] ?? l;
	});
	const out: string[] = [];
	let i = 0;
	while (i < words.length) {
		let matched = 0;
		for (let len = Math.min(MAX_PHRASE, words.length - i); len > 0; len--) {
			const id = `w_${lower.slice(i, i + len).join('_')}`;
			if (lexicon.has(id)) {
				out.push(id);
				matched = len;
				break;
			}
		}
		if (matched) {
			i += matched;
			continue;
		}
		const w = words[i];
		if (/^\d+$/.test(w)) out.push(...numberClips(Number(w)));
		else if (/^[A-Z]{1,5}$/.test(w)) out.push(...letterClips(w));
		else return null;
		i++;
	}
	return out.every((id) => lexicon.has(id)) ? out : null;
}

/**
 * The whole call. When the pack cannot say the unit name, the device's own
 * Indonesian voice says it if there is one (`canSpeak`); otherwise the call
 * asks the patient to go to the room shown on the screen.
 */
export function callPlan(
	queueCode: string,
	unitName: string,
	lexicon: Lexicon,
	canSpeak = false
): Segment[] {
	const plan: Segment[] = [{ chime: true }, { clip: 'call_number' }];
	plan.push(...codeClips(queueCode).map((clip) => ({ clip })));
	plan.push({ pause: COMMA });
	const name = nameClips(unitName, lexicon);
	if (name) plan.push({ clip: 'call_go_to' }, ...name.map((clip) => ({ clip })));
	else if (canSpeak) plan.push({ clip: 'call_go_to' }, { speech: unitName });
	else plan.push({ clip: 'call_go_to_screen' });
	return plan;
}

/** The text of a call, for a device that could not load the voice pack. */
export function callText(queueCode: string, unitName: string): string {
	const words = codeClips(queueCode).map((id) =>
		id.startsWith('letter_') ? LETTERS[id.slice(7)] : NUMBERS[id]
	);
	return `Nomor antrean ${words.join(' ')}, silakan ke ${unitName}`;
}
