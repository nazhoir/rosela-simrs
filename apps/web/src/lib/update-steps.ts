// SPDX-License-Identifier: AGPL-3.0-or-later
import type { Schemas } from '@rosela/api-client';

type Phase = Schemas['UpdatePhase'];
export type UpdateStep = { phase: Phase; state: 'done' | 'now' | 'next' };

const order: Phase[] = [
	'preparing',
	'waiting',
	'backing_up',
	'stopping',
	'installing',
	'migrating',
	'starting',
	'finishing'
];

/** The steps of a running update, with the one it is at. */
export function updateSteps(phase: Phase): UpdateStep[] {
	// Going back is a way of its own: the list of steps no longer fits.
	if (phase === 'rolling_back') return [{ phase, state: 'now' }];
	const at = order.indexOf(phase);
	return order.map((p, i) => ({ phase: p, state: i < at ? 'done' : i === at ? 'now' : 'next' }));
}
