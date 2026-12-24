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

/** The clock time of an ISO timestamp in WIB, for example "08.12". */
export function formatTime(iso: string | null | undefined): string {
	return iso ? timeFormat.format(new Date(iso)) : '-';
}

/** L, P or a dash. */
export function sexShort(sex: string): string {
	return t(`sex.short.${sex}`);
}
