// SPDX-License-Identifier: AGPL-3.0-or-later
import { fieldErrors } from '@rosela/forms';
import { t } from '@rosela/i18n';
import type { z } from 'zod';

/** Parses a form; returns data or Indonesian messages per field. */
export function validate<S extends z.ZodType>(
	schema: S,
	value: unknown
): { data: z.infer<S>; errors: null } | { data: null; errors: Record<string, string> } {
	const result = schema.safeParse(value);
	if (result.success) return { data: result.data, errors: null };
	const codes = fieldErrors(result.error);
	return {
		data: null,
		errors: Object.fromEntries(Object.entries(codes).map(([k, v]) => [k, t(v)]))
	};
}

/** What was typed without surrounding spaces; undefined when that is nothing. */
export function given(text: string): string | undefined {
	return text.trim() || undefined;
}

/** A list of ticked options with one of them ticked or cleared. */
export function toggle(list: string[], key: string, on: boolean): string[] {
	return on ? [...new Set([...list, key])] : list.filter((x) => x !== key);
}
