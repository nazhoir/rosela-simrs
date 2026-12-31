// SPDX-License-Identifier: AGPL-3.0-or-later
import { expect, test } from 'bun:test';
import { compoundQuantity, rxLines } from './prescription';

const para = { unit: 'tablet', strength: '500 mg' };

test('a compound takes a part of the unit or of the strength', () => {
	expect(compoundQuantity('1/2 tablet', '12', para)).toBe('6');
	expect(compoundQuantity('0,5', '12', para)).toBe('6');
	expect(compoundQuantity('125 mg', '10', para)).toBe('2.5');
	expect(compoundQuantity('100 mg', '3', { unit: 'tablet', strength: '300 mg' })).toBe('1');
	expect(compoundQuantity('1/3 tablet', '10', para)).toBe('3.34');
});

test('a quantity that cannot be known is left to the doctor', () => {
	expect(compoundQuantity('secukupnya', '12', para)).toBeNull();
	expect(compoundQuantity('2 mL', '12', para)).toBeNull();
	expect(compoundQuantity('60 mg', '12', { unit: 'botol', strength: '120 mg/5 mL' })).toBeNull();
	expect(compoundQuantity('1/2 tablet', '', para)).toBeNull();
	expect(compoundQuantity('1/0 tablet', '12', para)).toBeNull();
});

test('the drugs of a compound are one line', () => {
	const item = {
		drug_id: 'd',
		dose: '1',
		frequency: '3 x 1',
		route: 'oral',
		quantity: '6'
	} as const;
	const lines = rxLines({
		items: [
			{ ...item, id: 'a', drug_name: 'A' },
			{ ...item, id: 'b', drug_name: 'B', compound_id: 'c', per_unit: '1/2 tablet' }
		],
		compounds: [
			{
				id: 'c',
				name: 'Puyer',
				method: 'Puyer',
				quantity: '12',
				unit: 'bungkus',
				dose: '1 bungkus',
				frequency: '3 x 1',
				route: 'oral'
			}
		]
	});
	expect(lines.map((l) => [l.name, l.items.length])).toEqual([
		['A', 1],
		['Puyer', 1]
	]);
});
