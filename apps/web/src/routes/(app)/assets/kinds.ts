// SPDX-License-Identifier: AGPL-3.0-or-later
import type { Schemas } from '@rosela/api-client';

export const assetKinds: readonly Schemas['AssetKind'][] = [
	'medical',
	'instrument_set',
	'office',
	'computer',
	'furniture',
	'vehicle',
	'building',
	'other'
];
export const assetSources: readonly Schemas['AssetSource'][] = ['purchase', 'grant', 'other'];
export const assetConditions: readonly Schemas['AssetCondition'][] = [
	'good',
	'minor_damage',
	'broken'
];
export const assetStatuses: readonly Schemas['AssetStatus'][] = [
	'in_use',
	'stored',
	'lent',
	'retired'
];
