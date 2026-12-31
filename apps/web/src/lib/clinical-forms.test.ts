// SPDX-License-Identifier: AGPL-3.0-or-later
import { expect, test } from 'bun:test';
import {
	ageText,
	answerText,
	dailyTotals,
	fromVitals,
	localInput,
	monthsBetween,
	suits,
	toAnswers,
	toTyped,
	type Item
} from './clinical-forms';

const item = (id: string, kind: Item['kind'], more: Partial<Item> = {}) =>
	({ id, kind, label: id, optional: false, decimals: 0, ...more }) as Item;
const items = [
	item('weight', 'number', { unit: 'kg', decimals: 1, vital: 'weight' }),
	item('cough', 'yes_no'),
	item('contact', 'choice', {
		options: [
			{ value: 'none', label: 'Tidak ada' },
			{ value: 'home', label: 'Serumah' }
		]
	}),
	item('bmi', 'calculated', { unit: 'kg/m²' })
];

test('numbers are typed with a comma and sent as numbers', () => {
	expect(toAnswers(items, { weight: '60,5', cough: false, contact: '', bmi: 20 })).toEqual({
		weight: 60.5,
		cough: false
	});
	expect(toTyped(items, { weight: 60.5, cough: true })).toEqual({ weight: '60,5', cough: true });
});

test('what is not a number is not lost on the way', () => {
	expect(toAnswers(items, { weight: '6o' })).toEqual({ weight: '6o' });
	expect(toAnswers(items, { weight: '  ' })).toEqual({});
});

test('answers read as text', () => {
	const text = (i: number, v: unknown) => answerText(items[i]!, v);
	expect(text(0, 60.5)).toBe('60,5 kg');
	expect(text(1, false)).toBe('Tidak');
	expect(text(2, 'home')).toBe('Serumah');
	expect(text(2, undefined)).toBe('');
	expect(answerText({ ...items[2]!, kind: 'multi' }, ['none', 'home'])).toBe('Tidak ada, Serumah');
});

test('vital signs fill the questions that ask for them', () => {
	expect(fromVitals(items, { weight: '61.5', height: 160 })).toEqual({ weight: '61,5' });
	expect(fromVitals(items, null)).toEqual({});
});

test('forms suit a sex and an age', () => {
	const toddler = { sex: 'female', ageMonths: 20 };
	expect(suits(null, toddler)).toBe(true);
	expect(suits({ sex: 'male' }, toddler)).toBe(false);
	expect(suits({ min_age_months: 20, below_age_months: 21 }, toddler)).toBe(true);
	expect(suits({ below_age_months: 20 }, toddler)).toBe(false);
	expect(monthsBetween('2024-05-31', '2026-01-30')).toBe(19);
	expect(monthsBetween('2024-05-30', '2026-01-30')).toBe(20);
	expect([ageText(20), ageText(24)]).toEqual(['20 bulan', '2 tahun']);
});

test('items that are added up have a total for each day', () => {
	const fluid = { ...items[0]!, id: 'in', daily_total: true };
	const entry = (observed_at: string, answers: Record<string, unknown>) => ({
		observed_at,
		answers
	});
	const days = dailyTotals(
		[fluid, items[1]!],
		[
			entry('2026-12-30T08:00', { in: 200 }),
			entry('2026-12-30T20:00', { in: 150 }),
			entry('2026-12-31T08:00', {}),
			entry('2027-01-01T08:00', { in: 0 })
		],
		(m) => m.slice(0, 10)
	);
	expect(days.map((d) => [d.day, d.totals.map((x) => x.value)])).toEqual([
		['2026-12-30', [350]],
		['2027-01-01', [0]]
	]);
});

test('a moment is typed in the time of the device', () => {
	const typed = localInput(new Date('2026-12-31T05:30:00Z'));
	expect(new Date(typed).toISOString()).toBe('2026-12-31T05:30:00.000Z');
});
