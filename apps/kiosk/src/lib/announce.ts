// SPDX-License-Identifier: AGPL-3.0-or-later
// The spoken call of the queue display, generated on the device (no audio
// files and no network): "Nomor antrean P D nol nol lima, silakan ke Poli
// Penyakit Dalam".

const DIGITS = [
	'nol',
	'satu',
	'dua',
	'tiga',
	'empat',
	'lima',
	'enam',
	'tujuh',
	'delapan',
	'sembilan'
];

/** The text to speak for a call. Letters and digits are read one by one. */
export function callText(queueCode: string, unitName: string): string {
	const spoken = [...queueCode]
		.filter((c) => c !== '-')
		.map((c) => (/\d/.test(c) ? DIGITS[Number(c)] : c.toUpperCase()))
		.join(' ');
	return `Nomor antrean ${spoken}, silakan ke ${unitName}`;
}

/** Speaks a call with an Indonesian voice when the device has one. */
export function speak(text: string) {
	if (typeof speechSynthesis === 'undefined') return;
	const u = new SpeechSynthesisUtterance(text);
	u.lang = 'id-ID';
	u.rate = 0.9;
	const voice = speechSynthesis.getVoices().find((v) => v.lang.startsWith('id'));
	if (voice) u.voice = voice;
	speechSynthesis.speak(u);
}
