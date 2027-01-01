// SPDX-License-Identifier: AGPL-3.0-or-later
// References of BPJS as codes with their names, whatever their columns are
// called: `kode` and `nama` at VClaim, `kdDokter` and `nmDokter` at PCare.
import type { Schemas } from '@rosela/api-client';

export type Term = { code: string; name: string };

export function termsOf(table: Schemas['BpjsTable']): Term[] {
	const find = (whole: string, start: string) => {
		const exact = table.columns.indexOf(whole);
		return exact >= 0 ? exact : table.columns.findIndex((c) => c.startsWith(start));
	};
	const code = find('kode', 'kd');
	const name = find('nama', 'nm');
	return table.rows
		.map((r) => ({ code: r[code] ?? '', name: r[name] ?? '' }))
		.filter((x) => x.code);
}
