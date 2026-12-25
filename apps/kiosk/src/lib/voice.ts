// SPDX-License-Identifier: AGPL-3.0-or-later
// Plays calls on the queue display from one small voice pack: a manifest and
// one compressed audio file holding every clip back to back. The file is
// fetched and decoded once; each call then only schedules slices of that
// one buffer, so a call costs no network, no decoding and no new memory.
// The chime is made by two oscillators, without a file.
import { callPlan, callText, type Lexicon, type Segment } from './announce.js';

export type VoiceManifest = {
	version: 1;
	/** Sample rate the pack was made at, in Hz. */
	sampleRate: number;
	/** Audio files, relative to the manifest; the first one the device plays is used. */
	files: { ogg?: string; mp3?: string };
	/** Clip id to [start, duration] in seconds within the audio file. */
	clips: Record<string, [number, number]>;
	aliases?: Record<string, string>;
};

/** Where the kiosk app serves its voice pack. */
export const VOICE_URL = import.meta.env.VITE_ROSELA_VOICE_URL ?? '/voice/manifest.json';

/** Gap between two clips of a call, in seconds. */
const GAP = 0.05;
/**
 * Extra time played after each clip. Packs keep silence around every clip,
 * so this only covers the few milliseconds that some MP3 decoders shift.
 */
const TAIL = 0.08;
/** Calls waiting to be said; older ones are dropped when more arrive. */
const MAX_WAITING = 4;

function sleep(seconds: number) {
	return new Promise<void>((resolve) => setTimeout(resolve, seconds * 1000));
}

function indonesianVoice(): SpeechSynthesisVoice | undefined {
	if (typeof speechSynthesis === 'undefined') return undefined;
	return speechSynthesis.getVoices().find((v) => v.lang.toLowerCase().startsWith('id'));
}

/** Speaks text with the device's own voice; resolves when it is done. */
function speakNative(text: string): Promise<void> {
	if (typeof speechSynthesis === 'undefined') return Promise.resolve();
	return new Promise((resolve) => {
		const u = new SpeechSynthesisUtterance(text);
		u.lang = 'id-ID';
		u.rate = 0.9;
		const voice = indonesianVoice();
		if (voice) u.voice = voice;
		const done = () => {
			clearTimeout(guard);
			resolve();
		};
		// Some engines never fire `end`; do not hold the queue for long.
		const guard = setTimeout(done, 15_000);
		u.onend = done;
		u.onerror = done;
		speechSynthesis.speak(u);
	});
}

export class Announcer {
	#url: string;
	#ctx: AudioContext | null = null;
	#buffer: AudioBuffer | null = null;
	#manifest: VoiceManifest | null = null;
	#loading: Promise<boolean> | null = null;
	#waiting: { key: string; plan: Segment[] | string }[] = [];
	#busy = false;
	#current: string | null = null;

	constructor(url = VOICE_URL) {
		this.#url = url;
	}

	/** Whether the voice pack is loaded and decoded. */
	get loaded() {
		return this.#buffer !== null;
	}

	#context(): AudioContext | null {
		if (this.#ctx) return this.#ctx;
		if (typeof AudioContext === 'undefined') return null;
		try {
			// Speech needs no more than the pack's rate; a low rate keeps the
			// decoded buffer small (about 4 MB for the default pack).
			this.#ctx = new AudioContext({ sampleRate: 16_000, latencyHint: 'playback' });
		} catch {
			this.#ctx = new AudioContext({ latencyHint: 'playback' });
		}
		return this.#ctx;
	}

	/**
	 * Allows sound. Browsers only start audio after a touch or click, so call
	 * this from one; a kiosk shell that allows autoplay returns true at once.
	 */
	async unlock(): Promise<boolean> {
		const ctx = this.#context();
		if (!ctx) return false;
		if (ctx.state !== 'running') await ctx.resume().catch(() => undefined);
		// `resume` can stay pending without a click; do not wait for it.
		await sleep(0.05);
		return ctx.state === 'running';
	}

	/** Fetches and decodes the pack once. Returns whether it is usable. */
	load(): Promise<boolean> {
		// A failed load is tried again on the next call, for example once the
		// network is back.
		this.#loading ??= this.#load().then((ok) => {
			if (!ok) this.#loading = null;
			return ok;
		});
		return this.#loading;
	}

	async #load(): Promise<boolean> {
		const ctx = this.#context();
		if (!ctx) return false;
		try {
			const res = await fetch(this.#url);
			if (!res.ok) return false;
			const manifest = (await res.json()) as VoiceManifest;
			const probe = typeof Audio === 'undefined' ? null : new Audio();
			const file =
				manifest.files.ogg && probe?.canPlayType('audio/ogg; codecs=opus')
					? manifest.files.ogg
					: manifest.files.mp3;
			if (!file) return false;
			const audio = await fetch(new URL(file, new URL(this.#url, location.href)));
			if (!audio.ok) return false;
			this.#buffer = await ctx.decodeAudioData(await audio.arrayBuffer());
			this.#manifest = manifest;
			return true;
		} catch {
			return false;
		}
	}

	get #lexicon(): Lexicon {
		const clips = this.#manifest?.clips ?? {};
		return { has: (id) => id in clips, aliases: this.#manifest?.aliases };
	}

	/** Announces a call. Calls are said one after another, never on top of each other. */
	async call(queueCode: string, unitName: string) {
		const key = `${queueCode}|${unitName}`;
		if (await this.load()) {
			this.#enqueue(key, callPlan(queueCode, unitName, this.#lexicon, !!indonesianVoice()));
		} else {
			this.#enqueue(key, callText(queueCode, unitName));
		}
	}

	/** Says that sound is on, so staff can hear the speakers work. */
	async test() {
		if (await this.load()) this.#enqueue('test', [{ chime: true }, { clip: 'call_sound_on' }]);
		else this.#enqueue('test', 'Suara panggilan aktif');
	}

	#enqueue(key: string, plan: Segment[] | string) {
		// A call that is being said or already waits is not queued again.
		if (key === this.#current || this.#waiting.some((w) => w.key === key)) return;
		this.#waiting.push({ key, plan });
		if (this.#waiting.length > MAX_WAITING) this.#waiting.shift();
		void this.#drain();
	}

	async #drain() {
		if (this.#busy) return;
		this.#busy = true;
		try {
			for (let next = this.#waiting.shift(); next; next = this.#waiting.shift()) {
				this.#current = next.key;
				if (typeof next.plan === 'string') await speakNative(next.plan);
				else await this.#play(next.plan);
				await sleep(0.6);
			}
		} finally {
			this.#current = null;
			this.#busy = false;
		}
	}

	/** Plays a plan; clips in a row are scheduled together on the audio clock. */
	async #play(plan: Segment[]) {
		const ctx = this.#ctx;
		const buffer = this.#buffer;
		const clips = this.#manifest?.clips;
		if (!ctx || !buffer || !clips) return;
		if (ctx.state !== 'running') await ctx.resume().catch(() => undefined);
		let at = ctx.currentTime + 0.05;
		for (const s of plan) {
			if ('speech' in s) {
				await sleep(at - ctx.currentTime);
				await speakNative(s.speech);
				at = ctx.currentTime + GAP;
			} else if ('pause' in s) {
				at += s.pause;
			} else if ('chime' in s) {
				at = chime(ctx, at) + 0.25;
			} else {
				const slice = clips[s.clip];
				if (!slice) continue;
				const [start, duration] = slice;
				const src = ctx.createBufferSource();
				src.buffer = buffer;
				src.connect(ctx.destination);
				src.start(at, start, duration + TAIL);
				at += duration + GAP;
			}
		}
		await sleep(at - ctx.currentTime);
	}
}

/** A two-tone chime starting at `at`; returns when it ends. */
function chime(ctx: AudioContext, at: number): number {
	const tones: [number, number][] = [
		[659.25, at],
		[523.25, at + 0.45]
	];
	for (const [freq, start] of tones) {
		const osc = ctx.createOscillator();
		const gain = ctx.createGain();
		osc.type = 'sine';
		osc.frequency.value = freq;
		gain.gain.setValueAtTime(0.0001, start);
		gain.gain.exponentialRampToValueAtTime(0.35, start + 0.02);
		gain.gain.exponentialRampToValueAtTime(0.0001, start + 0.9);
		osc.connect(gain).connect(ctx.destination);
		osc.start(start);
		osc.stop(start + 0.95);
	}
	return at + 1.35;
}

/** The display's one announcer. */
export const announcer = new Announcer();
