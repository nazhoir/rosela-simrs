// SPDX-License-Identifier: AGPL-3.0-or-later
import { messages, type MessageCode } from './messages.id';

export { messages, type MessageCode };

/** Looks up a message and fills `{name}` placeholders. */
export function t(
	code: MessageCode | string,
	params: Record<string, string | number> = {}
): string {
	const text: string = (messages as Record<string, string>)[code] ?? code;
	return text.replace(/\{(\w+)\}/g, (_, key: string) => String(params[key] ?? `{${key}}`));
}

/** The API error body: `{"error": {"code", "message", "params"}}`. */
export interface ApiErrorBody {
	error: { code: string; message: string; params: Record<string, string> };
}

export function isApiErrorBody(value: unknown): value is ApiErrorBody {
	return (
		typeof value === 'object' &&
		value !== null &&
		'error' in value &&
		typeof (value as ApiErrorBody).error?.code === 'string'
	);
}

/**
 * Indonesian text for any error value returned by the API client. A general
 * message ("this field is required") names its field, unless `bare` is set
 * because the text already stands under that field.
 */
export function errorText(value: unknown, { bare = false } = {}): string {
	if (isApiErrorBody(value)) {
		const { code, params } = value.error;
		if (!(code in messages)) return t('common.internal');
		const field = `field.${params?.field}`;
		const named = !bare && code.startsWith('common.') && field in messages;
		return named ? `${t(field)}: ${t(code, params)}` : t(code, params);
	}
	return t('common.network');
}

const rupiah = new Intl.NumberFormat('id-ID', {
	style: 'currency',
	currency: 'IDR',
	minimumFractionDigits: 0,
	maximumFractionDigits: 2
});
const dateTime = new Intl.DateTimeFormat('id-ID', {
	dateStyle: 'medium',
	timeStyle: 'short',
	timeZone: 'Asia/Jakarta'
});

/** Formats a decimal string from the API ("150000.00") as Rupiah. */
export function formatRupiah(amount: string): string {
	return rupiah.format(Number(amount));
}

/** Formats an ISO 8601 timestamp in WIB. */
export function formatDateTime(iso: string): string {
	return `${dateTime.format(new Date(iso))} WIB`;
}
