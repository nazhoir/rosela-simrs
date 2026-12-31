// SPDX-License-Identifier: AGPL-3.0-or-later
// Clinical forms (screenings and the like). The server decides which
// questions apply and what the answers come to; this only turns answers
// into inputs and back, and into text for reading and printing.
import type { Schemas } from '@rosela/api-client';
import { formatDate } from '#lib/format.js';

export type Item = Schemas['FormItem'];
export type Answers = Record<string, unknown>;

/** Tone of the badge of a result. */
export function levelTone(
	level: string | null | undefined
): 'neutral' | 'primary' | 'success' | 'danger' {
	if (level === 'normal') return 'success';
	if (level === 'high' || level === 'critical') return 'danger';
	return level === 'moderate' ? 'primary' : 'neutral';
}

/** Tone of the box of a result. */
export function levelAlert(level: string): 'info' | 'danger' | 'success' {
	if (level === 'normal') return 'success';
	return level === 'high' || level === 'critical' ? 'danger' : 'info';
}

/** A number the way it is written in Indonesian ("36,8"). */
export function showNumber(value: number): string {
	return value.toLocaleString('id-ID', { useGrouping: false, maximumFractionDigits: 6 });
}

/** An answer as people read it; empty when the question was left open. */
export function answerText(item: Item, value: unknown): string {
	if (value === undefined || value === null || value === '') return '';
	const label = (v: unknown) => item.options?.find((o) => o.value === v)?.label ?? String(v);
	if (typeof value === 'boolean') return value ? 'Ya' : 'Tidak';
	if (typeof value === 'number') return [showNumber(value), item.unit].filter(Boolean).join(' ');
	if (Array.isArray(value)) return value.map(label).join(', ');
	if (item.kind === 'date') return formatDate(String(value));
	return item.kind === 'choice' ? label(value) : String(value);
}

/**
 * The answers to send: open questions are left out, and typed numbers are
 * read with a decimal comma or point. What is not a number is sent as typed,
 * so that the server refuses it instead of it being lost.
 */
export function toAnswers(items: readonly Item[], typed: Answers): Answers {
	const out: Answers = {};
	for (const item of items) {
		const value = typed[item.id];
		if (value === undefined || value === null || value === '') continue;
		if (item.kind === 'calculated') continue;
		if (item.kind === 'number') {
			const text = String(value).trim();
			const number = Number(text.replace(',', '.'));
			if (text !== '') out[item.id] = Number.isNaN(number) ? text : number;
		} else out[item.id] = value;
	}
	return out;
}

/** Saved answers as the inputs hold them. */
export function toTyped(items: readonly Item[], answers: Answers): Answers {
	const out: Answers = {};
	for (const item of items) {
		const value = answers[item.id];
		if (value === undefined || value === null) continue;
		out[item.id] = typeof value === 'number' ? showNumber(value) : value;
	}
	return out;
}

/** First answers from the vital signs of the visit. */
export function fromVitals(
	items: readonly Item[],
	vitals: Partial<Record<string, unknown>> | null | undefined
): Answers {
	const answers: Answers = {};
	for (const item of items) {
		const value = item.vital ? vitals?.[item.vital] : undefined;
		if (value !== undefined && value !== null) answers[item.id] = Number(value);
	}
	return toTyped(items, answers);
}

/** Whether a form is meant for this patient. */
export function suits(
	applies: Schemas['FormApplies'] | null | undefined,
	patient: { sex: string; ageMonths: number }
): boolean {
	if (!applies) return true;
	return (
		(!applies.sex || applies.sex === patient.sex) &&
		(applies.min_age_months == null || patient.ageMonths >= applies.min_age_months) &&
		(applies.below_age_months == null || patient.ageMonths < applies.below_age_months)
	);
}

/** Whole months between two calendar days (`YYYY-MM-DD`). */
export function monthsBetween(birth: string, day: string): number {
	const [y1, m1, d1] = birth.split('-').map(Number) as [number, number, number];
	const [y2, m2, d2] = day.split('-').map(Number) as [number, number, number];
	return Math.max(0, (y2 - y1) * 12 + (m2 - m1) - (d2 < d1 ? 1 : 0));
}

/** "4 bulan" under two years, "35 tahun" after. */
export function ageText(months: number): string {
	return months < 24 ? `${months} bulan` : `${Math.floor(months / 12)} tahun`;
}
