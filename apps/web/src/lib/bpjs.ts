// SPDX-License-Identifier: AGPL-3.0-or-later
// Asks BPJS for a reference.
import type { Schemas } from '@rosela/api-client';
import { api } from './api.js';
import { termsOf } from './bpjs-terms.js';
import { session } from './session.svelte.js';

export type Query = Partial<Record<Schemas['LookupParam'], string>>;

/** The terms of a reference, or the error of asking for them. */
export async function askTerms(lookup: Schemas['BpjsLookup'], query: Query = {}) {
	const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/bpjs/lookups/{lookup}', {
		params: { path: { facility_id: session.facilityId!, lookup }, query: query as never }
	});
	return { terms: data ? termsOf(data) : null, error };
}
