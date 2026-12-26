// SPDX-License-Identifier: AGPL-3.0-or-later
/// <reference types="bun" />
// The announcer against a fake Web Audio clock: the pack is fetched and
// decoded once, calls play one after another, and each clip is a slice of
// the same buffer.
import { afterAll, beforeAll, expect, test } from 'bun:test';
import manifest from '../../static/voice/manifest.json';

type Started = { when: number; offset: number; duration: number; buffer: unknown };

const started: Started[] = [];
let decodes = 0;
let fetches = 0;
const buffer = { kind: 'decoded pack' };

class FakeParam {
	value = 0;
	setValueAtTime() {}
	exponentialRampToValueAtTime() {}
}
class FakeNode {
	connect(next?: unknown) {
		return next ?? this;
	}
}
class FakeContext {
	state = 'suspended';
	currentTime = 0;
	destination = {};
	readonly origin = performance.now();
	constructor() {
		setInterval(() => (this.currentTime = (performance.now() - this.origin) / 1000), 5);
	}
	async resume() {
		this.state = 'running';
	}
	async decodeAudioData() {
		decodes++;
		return buffer;
	}
	createBufferSource() {
		const node = new FakeNode() as FakeNode & {
			buffer: unknown;
			start: (when: number, offset: number, duration: number) => void;
		};
		node.start = (when: number, offset: number, duration: number) =>
			started.push({ when, offset, duration, buffer: node.buffer });
		return node;
	}
	createOscillator() {
		return Object.assign(new FakeNode(), {
			frequency: new FakeParam(),
			type: '',
			start() {},
			stop() {}
		});
	}
	createGain() {
		return Object.assign(new FakeNode(), { gain: new FakeParam() });
	}
}

const g = globalThis as Record<string, unknown>;
const saved = { AudioContext: g.AudioContext, fetch: g.fetch, location: g.location };

beforeAll(() => {
	g.AudioContext = FakeContext;
	g.location = { href: 'http://kiosk.test/display' };
	g.fetch = async (url: string | URL) => {
		fetches++;
		return String(url).endsWith('.json')
			? Response.json(manifest)
			: new Response(new Uint8Array(8));
	};
});

afterAll(() => Object.assign(g, saved));

test('calls are said in order from one decoded buffer', async () => {
	const { Announcer } = await import('./voice');
	const a = new Announcer('/voice/manifest.json');
	expect(await a.unlock()).toBe(true);
	await a.call('A-001', 'Poli Umum');
	await a.call('A-001', 'Poli Umum'); // already being said: not queued again
	await a.call('B-002', 'Loket 2');
	await new Promise((r) => setTimeout(r, 9_000));

	expect(decodes).toBe(1);
	expect(fetches).toBe(2);
	const clips: Record<string, number[]> = manifest.clips;
	const offsets = started.map((s) => s.offset);
	const expected = [
		'call_number',
		'letter_a',
		'n1',
		'call_go_to',
		'w_poli',
		'w_umum',
		'call_number',
		'letter_b',
		'n2',
		'call_go_to',
		'w_loket',
		'n2'
	].map((id) => clips[id][0]);
	expect(offsets.slice(0, expected.length)).toEqual(expected);
	expect(started.every((s) => s.buffer === buffer)).toBe(true);
	// Clips never overlap on the audio clock.
	for (let i = 1; i < started.length; i++) {
		const prev = started[i - 1];
		const prevClip = Object.values(clips).find(([s]) => s === prev.offset)!;
		expect(started[i].when).toBeGreaterThanOrEqual(prev.when + prevClip[1]);
	}
}, 20_000);
