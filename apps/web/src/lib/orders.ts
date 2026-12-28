// SPDX-License-Identifier: AGPL-3.0-or-later
// What laboratory and radiology orders have in common.
import type { Schemas } from '@rosela/api-client';

interface Order<S> {
	status: S;
	priority: Schemas['LabOrderEntry']['priority'];
}

/** How many orders each status filter shows. */
export function countByStatus<S extends string>(
	filters: readonly (readonly [S | 'all', string])[],
	orders: Order<S>[]
): Record<string, number> {
	return Object.fromEntries(
		filters.map(([key]) => [
			key,
			key === 'all' ? orders.length : orders.filter((o) => o.status === key).length
		])
	);
}

/** The orders of a status, urgent ones first. */
export function worklist<S extends string, O extends Order<S>>(
	orders: (O & Order<S>)[],
	filter: S | 'all'
): O[] {
	return (filter === 'all' ? orders : orders.filter((o) => o.status === filter)).toSorted((a, b) =>
		a.priority === b.priority ? 0 : a.priority === 'urgent' ? -1 : 1
	);
}

/** The badge colour of a laboratory result flag. */
export function flagTone(flag: string): 'neutral' | 'danger' | 'primary' {
	if (flag.startsWith('critical')) return 'danger';
	return flag === 'normal' ? 'neutral' : 'primary';
}

/** What the order dialog of an examination page collects. */
export interface NewOrder {
	chosen: string[];
	priority: 'routine' | 'urgent';
	note: string;
}

export const emptyOrder = (): NewOrder => ({ chosen: [], priority: 'routine', note: '' });
