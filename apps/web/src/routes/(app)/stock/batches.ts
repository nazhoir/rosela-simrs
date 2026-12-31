// SPDX-License-Identifier: AGPL-3.0-or-later
import type { Schemas } from '@rosela/api-client';
import { api } from '#lib/api.js';

/** A batch picked for a transfer or a stock count. */
export type PickLine = {
	drug_id: string;
	lot: Schemas['StockLot'];
	quantity: string;
	reason: string;
};

/** One batch that comes into a store. */
export type ReceiptLine = {
	drug_id: string;
	batch_no: string;
	expiry_date: string;
	quantity: string;
	unit_cost: string;
};

export const blankReceiptLine = (): ReceiptLine => ({
	drug_id: '',
	batch_no: '',
	expiry_date: '',
	quantity: '',
	unit_cost: ''
});

/** Expiry dates closer than this many days stand out. */
const EXPIRY_WARNING_DAYS = 90;
const DAY_MS = 86_400_000;

export function drugName(drugs: Schemas['Drug'][], id: string): string {
	const d = drugs.find((x) => x.id === id);
	return d ? `${d.name} ${d.strength ?? ''}`.trim() : '-';
}

/** The batches of a drug, in one store or in all of them. */
export async function lotsOf(
	facility_id: string,
	drug_id: string,
	store_id?: string
): Promise<Schemas['StockLot'][]> {
	const { data } = await api.GET('/api/v1/facilities/{facility_id}/pharmacy/stock/{drug_id}/lots', {
		params: { path: { facility_id, drug_id }, query: { store_id } }
	});
	return data?.items ?? [];
}

/** Adds a batch to the picked lines, once. */
export function pick(lines: PickLine[], drug_id: string, lot: Schemas['StockLot']): PickLine[] {
	if (lines.some((l) => l.lot.batch_id === lot.batch_id)) return lines;
	return [...lines, { drug_id, lot, quantity: '', reason: '' }];
}

export function expiryTone(day: string | null | undefined): 'neutral' | 'danger' {
	if (!day) return 'neutral';
	const days = (new Date(`${day}T00:00:00Z`).getTime() - Date.now()) / DAY_MS;
	return days < EXPIRY_WARNING_DAYS ? 'danger' : 'neutral';
}
