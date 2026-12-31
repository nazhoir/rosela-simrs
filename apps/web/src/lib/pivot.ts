// SPDX-License-Identifier: AGPL-3.0-or-later
// Reports that the user puts together: names, numbers and the ready-made
// ones. Every preset is run by crates/api/tests/pivot.rs.
import type { Schemas } from '@rosela/api-client';
import { t } from '@rosela/i18n';
import { formatDate } from '#lib/format.js';
import presetList from './report-presets.json';

export type Filter = { dimension: string; values: (string | null)[] };
export type Preset = {
	group: string;
	title: string;
	dataset: string;
	rows?: string[];
	column?: string;
	measures: string[];
	filters?: Filter[];
	top?: number;
};

export const presets: readonly Preset[] = presetList;

const months = new Intl.DateTimeFormat('id-ID', { month: 'short', year: 'numeric' });

/** A value of a dimension as people read it. */
export function valueText(
	dimension: Schemas['ReportDimension'] | undefined,
	value: string | null | undefined
): string {
	if (value === null || value === undefined) return 'Tidak dicatat';
	if (dimension?.labels) return t(`${dimension.labels}.${value}`);
	if (dimension?.code === 'day') return formatDate(value);
	if (dimension?.code === 'month') return months.format(new Date(`${value}-01T00:00:00`));
	if (dimension?.code === 'hour') return `${value}.00`;
	return value;
}

/** A measure with its unit ("Waktu tunggu, median (menit)"). */
export function measureText(measure: Schemas['ReportMeasure'] | undefined): string {
	if (!measure) return '';
	const unit = t(`pivot.unit.${measure.unit}`);
	return t(`pivot.measure.${measure.code}`) + (unit ? ` (${unit})` : '');
}

/** Money and counts whole, the rest with one decimal; empty for nothing. */
export function numberText(value: number | null | undefined, unit: string | undefined): string {
	if (value === null || value === undefined) return '';
	const maximumFractionDigits =
		unit === 'money' || unit === 'count' ? 0 : unit === 'quantity' ? 2 : 1;
	return value.toLocaleString('id-ID', { maximumFractionDigits });
}
