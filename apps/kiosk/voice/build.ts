// SPDX-License-Identifier: AGPL-3.0-or-later
// Builds the voice pack of the queue display: every clip trimmed, levelled
// and put back to back in one audio file (Opus and MP3), with a manifest of
// where each clip starts. Needs ffmpeg; clips without a recording need eSpeak NG.
//
//   bun voice/build.ts                     a whole pack made with eSpeak NG
//   bun voice/build.ts --from ~/rekaman    your own recordings, one file per clip
//   bun voice/build.ts --list              the clips to record, id and text
//
// Recordings are named after the clip id: `call_number.wav`, `letter_a.wav`,
// `n7.wav`, `w_poli.wav` (see --list). Numbers are built from n0..n11 and
// the number words, so 15 needs no clip of its own. Any audio format ffmpeg
// reads works. Extra `w_<word>.wav` files add
// words of unit names. Clips missing from the folder are made with eSpeak NG
// when it is installed, so a pack can be recorded a few clips at a time.
import { mkdirSync, mkdtempSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, parse, resolve } from 'node:path';
import { ALIASES, defaultClips, requiredClipIds } from '../src/lib/voice-clips.ts';

const RATE = 16_000;
/** Silence kept around each clip in the file, in seconds. */
const PAD = 0.1;
/** Level each clip is brought to (RMS, as a fraction of full scale). */
const TARGET_RMS = 0.1;
const PEAK = 0.9;
/** A sample this loud starts or ends a clip; quieter edges are cut. */
const EDGE = 0.02;

const args = process.argv.slice(2);
const opt = (name: string) => {
	const i = args.indexOf(name);
	return i >= 0 ? args[i + 1] : undefined;
};
const outDir = resolve(opt('--out') ?? join(import.meta.dir, '../static/voice'));
const fromDir = opt('--from');
const espeakVoice = opt('--voice') ?? 'id+f3';
const espeakSpeed = opt('--speed') ?? '140';
/** Where the recordings come from, kept in the manifest (for example a voice and its service). */
const sourceNote = opt('--source');

const clips = defaultClips();

if (args.includes('--list')) {
	for (const [id, text] of Object.entries(clips)) console.log(`${id}\t${text}`);
	process.exit(0);
}

function run(cmd: string[], input?: Uint8Array): Uint8Array {
	const p = Bun.spawnSync(cmd, { stdin: input, stdout: 'pipe', stderr: 'pipe' });
	if (p.exitCode !== 0) {
		throw new Error(`${cmd[0]} failed: ${p.stderr.toString().slice(0, 500)}`);
	}
	return p.stdout;
}

function has(bin: string): boolean {
	return Bun.which(bin) !== null;
}

/** Decodes audio to mono float samples at RATE. */
function decode(input: { file: string } | { wav: Uint8Array }): Float32Array {
	const src = 'file' in input ? ['-i', input.file] : ['-i', 'pipe:0'];
	const raw = run(
		['ffmpeg', '-v', 'error', ...src, '-ac', '1', '-ar', String(RATE), '-f', 'f32le', 'pipe:1'],
		'wav' in input ? input.wav : undefined
	);
	return new Float32Array(raw.buffer, raw.byteOffset, raw.byteLength / 4).slice();
}

function synth(text: string): Float32Array {
	const wav = run(['espeak-ng', '-v', espeakVoice, '-s', espeakSpeed, '--stdout', text]);
	return decode({ wav });
}

/** Cuts quiet edges and brings the clip to a common level. */
function tidy(x: Float32Array): Float32Array {
	let peak = 0;
	for (const v of x) peak = Math.max(peak, Math.abs(v));
	if (peak === 0) return new Float32Array(0);
	const edge = EDGE * peak;
	let a = 0;
	let b = x.length - 1;
	while (a < b && Math.abs(x[a]) < edge) a++;
	while (b > a && Math.abs(x[b]) < edge) b--;
	const keep = Math.round(0.02 * RATE);
	const y = x.slice(Math.max(0, a - keep), Math.min(x.length, b + keep));
	let sum = 0;
	for (const v of y) sum += v * v;
	const rms = Math.sqrt(sum / y.length);
	const gain = Math.min(TARGET_RMS / rms, PEAK / peak);
	for (let i = 0; i < y.length; i++) y[i] *= gain;
	// Short fades so a cut never clicks.
	const fade = Math.min(Math.round(0.005 * RATE), y.length >> 1);
	for (let i = 0; i < fade; i++) {
		y[i] *= i / fade;
		y[y.length - 1 - i] *= i / fade;
	}
	return y;
}

function recordings(dir: string): Map<string, string> {
	const found = new Map<string, string>();
	for (const name of readdirSync(dir)) {
		const { name: id } = parse(name);
		if (!found.has(id)) found.set(id, join(dir, name));
	}
	return found;
}

const recorded = fromDir ? recordings(resolve(fromDir)) : new Map<string, string>();
const canSynth = has('espeak-ng');
if (!has('ffmpeg')) throw new Error('ffmpeg is needed to build the voice pack');

const ids = new Set([
	...Object.keys(clips),
	...[...recorded.keys()].filter((id) => id.startsWith('w_'))
]);
const parts: { id: string; samples: Float32Array }[] = [];
const synthesized: string[] = [];
const skipped: string[] = [];
for (const id of ids) {
	const file = recorded.get(id);
	if (file) parts.push({ id, samples: tidy(decode({ file })) });
	else if (canSynth && clips[id]) {
		parts.push({ id, samples: tidy(synth(clips[id])) });
		synthesized.push(id);
	} else skipped.push(id);
}

const missing = requiredClipIds().filter((id) => !parts.some((p) => p.id === id));
if (missing.length > 0) {
	throw new Error(`these clips are needed and missing: ${missing.join(', ')}`);
}

const pad = Math.round(PAD * RATE);
const total = parts.reduce((n, p) => n + pad + p.samples.length, pad);
const all = new Float32Array(total);
const manifestClips: Record<string, [number, number]> = {};
let at = pad;
for (const p of parts) {
	all.set(p.samples, at);
	manifestClips[p.id] = [round(at / RATE), round(p.samples.length / RATE)];
	at += p.samples.length + pad;
}

function round(s: number) {
	return Math.round(s * 1000) / 1000;
}

mkdirSync(outDir, { recursive: true });
const tmp = mkdtempSync(join(tmpdir(), 'rosela-voice-'));
try {
	const raw = join(tmp, 'all.f32');
	writeFileSync(raw, new Uint8Array(all.buffer));
	const input = ['-f', 'f32le', '-ar', String(RATE), '-ac', '1', '-i', raw];
	run([
		'ffmpeg',
		'-v',
		'error',
		'-y',
		...input,
		'-c:a',
		'libopus',
		'-b:a',
		'20k',
		'-application',
		'voip',
		join(outDir, 'voice.ogg')
	]);
	run([
		'ffmpeg',
		'-v',
		'error',
		'-y',
		...input,
		'-c:a',
		'libmp3lame',
		'-b:a',
		'32k',
		join(outDir, 'voice.mp3')
	]);
} finally {
	rmSync(tmp, { recursive: true, force: true });
}

const manifest = {
	version: 1,
	sampleRate: RATE,
	source: sourceNote
		? synthesized.length > 0
			? `${sourceNote}, with ${synthesized.length} clips from eSpeak NG (${espeakVoice})`
			: sourceNote
		: fromDir
			? synthesized.length > 0
				? `recordings, with ${synthesized.length} clips from eSpeak NG (${espeakVoice})`
				: 'recordings'
			: `eSpeak NG (${espeakVoice}, speed ${espeakSpeed})`,
	files: { ogg: 'voice.ogg', mp3: 'voice.mp3' },
	aliases: ALIASES,
	clips: manifestClips
};
// One clip per line keeps the manifest short and its diffs readable.
const json = JSON.stringify(manifest, null, '\t').replace(
	/\[\s+([\d.]+),\s+([\d.]+)\s+\]/g,
	'[$1, $2]'
);
writeFileSync(join(outDir, 'manifest.json'), `${json}\n`);

console.log(`${parts.length} clips, ${round(total / RATE)} s of audio, written to ${outDir}`);
if (synthesized.length > 0 && fromDir)
	console.log(`made with eSpeak NG: ${synthesized.join(', ')}`);
if (skipped.length > 0) console.log(`left out (no recording): ${skipped.join(', ')}`);
