// SPDX-License-Identifier: AGPL-3.0-or-later
import { t } from '@rosela/i18n';

const dateFormat = new Intl.DateTimeFormat('id-ID', { dateStyle: 'medium', timeZone: 'UTC' });
const timeFormat = new Intl.DateTimeFormat('id-ID', {
	hour: '2-digit',
	minute: '2-digit',
	timeZone: 'Asia/Jakarta'
});

/** A calendar date from the API (`YYYY-MM-DD`), for example "14 Mar 1972". */
export function formatDate(day: string): string {
	return dateFormat.format(new Date(`${day}T00:00:00Z`));
}

const wibDay = new Intl.DateTimeFormat('id-ID', {
	day: 'numeric',
	month: 'short',
	year: 'numeric',
	timeZone: 'Asia/Jakarta'
});

/** The calendar day of an ISO timestamp in WIB, for example "14 Mar 2026". */
export function formatDay(iso: string | null | undefined): string {
	return iso ? wibDay.format(new Date(iso)) : '-';
}

/** The clock time of an ISO timestamp in WIB, for example "08.12". */
export function formatTime(iso: string | null | undefined): string {
	return iso ? timeFormat.format(new Date(iso)) : '-';
}

/** L, P or a dash. */
export function sexShort(sex: string): string {
	return t(`sex.short.${sex}`);
}

/**
 * A typed number, with a decimal comma or point: undefined when the box is
 * empty, NaN when it holds something else. NaN must be reported to the user;
 * JSON would send it as null and the value would be lost silently.
 */
export function readNumber(value: string | number | null | undefined): number | undefined {
	const text = String(value ?? '').trim();
	return text === '' ? undefined : Number(text.replace(',', '.'));
}

const isoDay = new Intl.DateTimeFormat('sv-SE', { timeZone: 'Asia/Jakarta' });

/** The calendar day in WIB of a moment as `YYYY-MM-DD`, as the API expects it. */
export function dayOf(moment: Date | string): string {
	return isoDay.format(new Date(moment));
}

export function today(): string {
	return dayOf(new Date());
}

/** The first day of the current month. */
export function monthStart(): string {
	return `${today().slice(0, 8)}01`;
}
