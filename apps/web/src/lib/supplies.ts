// SPDX-License-Identifier: AGPL-3.0-or-later
// Documents of the supplies: what each kind names and what may follow it.
import type { Schemas } from '@rosela/api-client';

export type Kind = Schemas['SupplyDocumentKind'];
export type Domain = Schemas['SupplyDomain'];

export const domains: readonly Domain[] = ['general', 'kitchen', 'asset', 'shop', 'pharmacy'];

/** Kinds that only ask or promise; the others move the stock. Goods are sold
 * on the page of the shop. */
export const purchasing: readonly Kind[] = ['proposal', 'order'];
export const moving: readonly Kind[] = [
	'receipt',
	'grant',
	'issue',
	'supplier_return',
	'disposal',
	'count'
];

export const hasSupplier = (k: Kind) => ['order', 'receipt', 'supplier_return'].includes(k);
export const hasCost = (k: Kind) => ['proposal', 'order', 'receipt', 'grant'].includes(k);
export const needsUnit = (k: Kind) => k === 'request' || k === 'issue';

/** The document that carries this one on, once it was granted or is open. */
export function next(document: {
	kind: Kind;
	domain: Domain;
	status: Schemas['SupplyStatus'];
}): Kind | null {
	if (document.kind === 'request' && document.status === 'approved') return 'issue';
	if (document.kind === 'proposal' && document.status === 'approved') return 'order';
	// Drugs are received by batch on the page of the pharmacy store.
	if (document.kind === 'order' && document.status === 'open' && document.domain !== 'pharmacy')
		return 'receipt';
	return null;
}

/** What is left of a line for the next document. */
export function remaining(line: Schemas['SupplyLine']): number {
	return Math.max(0, Number(line.approved ?? line.quantity) - Number(line.fulfilled));
}
