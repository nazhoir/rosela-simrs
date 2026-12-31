// SPDX-License-Identifier: AGPL-3.0-or-later
import type { Schemas } from '@rosela/api-client';

/** One line of a prescription: a drug on its own or a compounded one. */
export type RxLine = {
	key: string;
	name: string;
	dose: string;
	frequency: string;
	route: Schemas['Route'];
	instructions: string | null;
	compound: Schemas['Compound'] | null;
	items: Schemas['PrescriptionItem'][];
};

/** The lines as the patient gets them: the drugs of a compound are one line. */
export function rxLines(rx: Pick<Schemas['Prescription'], 'items' | 'compounds'>): RxLine[] {
	const plain = rx.items
		.filter((i) => !i.compound_id)
		.map((i) => ({
			key: i.id,
			name: i.drug_name,
			dose: i.dose,
			frequency: i.frequency,
			route: i.route,
			instructions: i.instructions ?? null,
			compound: null,
			items: [i]
		}));
	const compounded = rx.compounds.map((c) => ({
		key: c.id,
		name: c.name,
		dose: c.dose,
		frequency: c.frequency,
		route: c.route,
		instructions: c.instructions ?? null,
		compound: c,
		items: rx.items.filter((i) => i.compound_id === c.id)
	}));
	return [...plain, ...compounded];
}

/** "1/2 tablet" is 0.5 of `tablet`; null when it does not start with a number. */
function amount(text: string): { value: number; unit: string } | null {
	const m = /^\s*(\d+(?:[.,]\d+)?)(?:\s*\/\s*(\d+))?\s*(\S*)/.exec(text);
	if (!m) return null;
	const value = Number(m[1]!.replace(',', '.')) / Number(m[2] ?? 1);
	return Number.isFinite(value) ? { value, unit: m[3]!.toLowerCase() } : null;
}

/**
 * How much of a drug a compound takes, or null when the texts do not say:
 * `perUnit` counts the drug's own unit ("1/2 tablet") or its strength
 * ("125 mg" of a 500 mg tablet). Rounded up to two decimals.
 */
export function compoundQuantity(
	perUnit: string,
	units: string,
	drug: { unit: string; strength?: string | null }
): string | null {
	const each = amount(perUnit);
	const count = Number(units.trim().replace(',', '.'));
	if (!each || !(count > 0)) return null;
	let part: number;
	if (!each.unit || each.unit === drug.unit.toLowerCase()) part = each.value;
	else {
		// A strength per volume ("120 mg/5 mL") says nothing about one unit.
		const strength = drug.strength?.includes('/') ? null : amount(drug.strength ?? '');
		if (!strength || strength.unit !== each.unit || !strength.value) return null;
		part = each.value / strength.value;
	}
	return String(Math.ceil(Number((part * count * 100).toFixed(6))) / 100);
}
