// SPDX-License-Identifier: AGPL-3.0-or-later

/** Typed rupiah such as "1.250.000,50" as the API expects it: "1250000.50". */
export function rupiahInput(typed: string | number | null | undefined): string {
	return String(typed ?? '')
		.replace(/\./g, '')
		.replace(',', '.')
		.trim();
}

/** The same as a number; zero when the box is empty or holds something else. */
export function rupiahValue(typed: string | number | null | undefined): number {
	const n = Number(rupiahInput(typed) || 0);
	return Number.isFinite(n) ? n : 0;
}
