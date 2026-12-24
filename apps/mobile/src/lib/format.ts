// SPDX-License-Identifier: AGPL-3.0-or-later
// Plain formatting for the round list and the record. No React Native
// imports, so it can be tested with `bun test`.

type Vitals = {
	systolic?: number | null;
	diastolic?: number | null;
	pulse?: number | null;
	respiratory_rate?: number | null;
	temperature?: string | null;
	oxygen_saturation?: number | null;
};

/** "TD 130/85 · N 88 · S 36,8 °C · SpO2 98%", leaving out what is missing. */
export function vitalsLine(v: Vitals | null | undefined): string {
	if (!v) return '';
	const parts: string[] = [];
	if (v.systolic != null && v.diastolic != null) parts.push(`TD ${v.systolic}/${v.diastolic}`);
	if (v.pulse != null) parts.push(`N ${v.pulse}`);
	if (v.respiratory_rate != null) parts.push(`RR ${v.respiratory_rate}`);
	if (v.temperature != null) parts.push(`S ${v.temperature.replace('.', ',')} °C`);
	if (v.oxygen_saturation != null) parts.push(`SpO2 ${v.oxygen_saturation}%`);
	return parts.join(' · ');
}

const time = new Intl.DateTimeFormat('id-ID', {
	hour: '2-digit',
	minute: '2-digit',
	timeZone: 'Asia/Jakarta'
});
const dateTime = new Intl.DateTimeFormat('id-ID', {
	day: 'numeric',
	month: 'short',
	hour: '2-digit',
	minute: '2-digit',
	timeZone: 'Asia/Jakarta'
});

export const clock = (iso: string) => time.format(new Date(iso));
export const dayClock = (iso: string) => dateTime.format(new Date(iso));

/** The CPPT state of a patient on the round list. */
export function cpptLine(p: {
	notes_signed: number;
	my_draft: boolean;
	last_note_at?: string | null;
}): string {
	if (p.my_draft) return 'Draf CPPT Anda belum ditandatangani';
	if (p.notes_signed === 0) return 'Belum ada CPPT';
	const last = p.last_note_at ? `, terakhir ${clock(p.last_note_at)}` : '';
	return `${p.notes_signed} catatan CPPT${last}`;
}

/** A vital sign typed on the phone: empty is null, a comma is a decimal point. */
export function parseNumber(text: string): number | null | 'invalid' {
	const s = text.trim().replace(',', '.');
	if (!s) return null;
	const n = Number(s);
	return Number.isFinite(n) ? n : 'invalid';
}
