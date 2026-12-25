// SPDX-License-Identifier: AGPL-3.0-or-later
// The clips of the default voice pack of the queue display: each id with the
// Indonesian text it says. A call is put together from these clips, so a few
// dozen short recordings cover every queue number and most unit names.
//
// Id prefixes:
//   call_*   fixed phrases of a call
//   letter_* one letter, as it is spelled out
//   n*       numbers and number words (n0..n11, n_belas, n_puluh, ...)
//   w_*      words of unit names; `w_rawat_jalan` covers "rawat jalan"
//
// To add a word, add it here (or record `w_<word>.wav` for a custom pack)
// and rebuild the pack with `bun run voice:build` in packages/voice.

export const PHRASES: Record<string, string> = {
	call_number: 'Nomor antrean',
	call_go_to: 'silakan ke',
	call_go_to_screen: 'silakan menuju ruangan yang tertera di layar',
	call_sound_on: 'Suara panggilan aktif'
};

export const LETTERS: Record<string, string> = {
	a: 'a',
	b: 'be',
	c: 'ce',
	d: 'de',
	e: 'e',
	f: 'ef',
	g: 'ge',
	h: 'ha',
	i: 'i',
	j: 'je',
	k: 'ka',
	l: 'el',
	m: 'em',
	n: 'en',
	o: 'o',
	p: 'pe',
	q: 'ki',
	r: 'er',
	s: 'es',
	t: 'te',
	u: 'u',
	v: 'fe',
	w: 'we',
	x: 'eks',
	y: 'ye',
	z: 'zet'
};

export const NUMBERS: Record<string, string> = {
	n0: 'nol',
	n1: 'satu',
	n2: 'dua',
	n3: 'tiga',
	n4: 'empat',
	n5: 'lima',
	n6: 'enam',
	n7: 'tujuh',
	n8: 'delapan',
	n9: 'sembilan',
	n10: 'sepuluh',
	n11: 'sebelas',
	n_belas: 'belas',
	n_puluh: 'puluh',
	n_seratus: 'seratus',
	n_ratus: 'ratus',
	n_seribu: 'seribu',
	n_ribu: 'ribu'
};

/** Words and short phrases found in names of units, as they are spoken. */
export const WORDS: string[] = [
	'poli',
	'poliklinik',
	'klinik',
	'loket',
	'ruang',
	'unit',
	'instalasi',
	'layanan',
	'pelayanan',
	'pendaftaran',
	'informasi',
	'umum',
	'spesialis',
	'dokter',
	'gigi',
	'mulut',
	'dan',
	'anak',
	'penyakit dalam',
	'penyakit',
	'dalam',
	'kandungan',
	'kebidanan',
	'obstetri',
	'ginekologi',
	'bedah',
	'saraf',
	'mata',
	'telinga',
	'hidung',
	'tenggorokan',
	'kulit',
	'kelamin',
	'jantung',
	'paru',
	'jiwa',
	'psikologi',
	'rehabilitasi medik',
	'rehabilitasi',
	'medik',
	'medis',
	'fisioterapi',
	'gizi',
	'ortopedi',
	'urologi',
	'onkologi',
	'geriatri',
	'hemodialisa',
	'akupunktur',
	'laktasi',
	'imunisasi',
	'vaksinasi',
	'konseling',
	'ibu',
	'bayi',
	'keluarga',
	'berencana',
	'tumbuh kembang',
	'kesehatan',
	'farmasi',
	'apotek',
	'obat',
	'kasir',
	'pembayaran',
	'laboratorium',
	'radiologi',
	'rawat jalan',
	'rawat inap',
	'rawat',
	'jalan',
	'inap',
	'gawat darurat',
	'darurat',
	'administrasi',
	'pasien',
	'baru',
	'lama'
];

/** Other spellings that say the same word. */
export const ALIASES: Record<string, string> = {
	orthopedi: 'ortopedi',
	orthopedic: 'ortopedi',
	laborat: 'laboratorium',
	lab: 'laboratorium',
	apotik: 'apotek',
	hemodialisis: 'hemodialisa',
	rehab: 'rehabilitasi',
	medic: 'medik'
};

/** The clip id of a word or phrase of a unit name. */
export function wordId(phrase: string): string {
	return `w_${phrase.trim().toLowerCase().split(/\s+/).join('_')}`;
}

/** Every clip of the default pack, id to text. */
export function defaultClips(): Record<string, string> {
	const clips: Record<string, string> = { ...PHRASES, ...NUMBERS };
	for (const [l, text] of Object.entries(LETTERS)) clips[`letter_${l}`] = text;
	for (const w of WORDS) clips[wordId(w)] = w;
	return clips;
}

/** Clips that every pack must have: a pack without them cannot say a number. */
export function requiredClipIds(): string[] {
	return [
		...Object.keys(PHRASES),
		...Object.keys(NUMBERS),
		...Object.keys(LETTERS).map((l) => `letter_${l}`)
	];
}
