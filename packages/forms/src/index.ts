// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * Validation schemas shared by every client, written once with Zod. Issue
 * messages are i18n codes, so web and mobile show the same Indonesian text.
 * The server validates again; these schemas only give faster feedback.
 */
import { z } from 'zod';

const required = (max: number) =>
	z.string().trim().min(1, { message: 'common.required' }).max(max, { message: 'common.too_long' });

export const code = z
	.string()
	.trim()
	.transform((v) => v.toUpperCase())
	.pipe(
		z.string().regex(/^[A-Z0-9](?:[A-Z0-9-]{0,30}[A-Z0-9])$/, { message: 'common.code_invalid' })
	);

export const username = z
	.string()
	.trim()
	.transform((v) => v.toLowerCase())
	.pipe(z.string().regex(/^[a-z0-9._-]{3,64}$/, { message: 'auth.username_invalid' }));

export const password = z
	.string()
	.min(12, { message: 'auth.password_too_short' })
	.max(128, { message: 'auth.password_too_long' });

export const facilityKind = z.enum([
	'clinic',
	'hospital_a',
	'hospital_b',
	'hospital_c',
	'hospital_d',
	'other'
]);
export const unitKind = z.enum([
	'registration',
	'outpatient',
	'inpatient',
	'emergency',
	'pharmacy',
	'laboratory',
	'radiology',
	'cashier',
	'administration',
	'other'
]);

export const loginForm = z.object({
	username: z.string().trim().min(1, { message: 'common.required' }),
	password: z.string().min(1, { message: 'common.required' })
});

export const mfaCodeForm = z.object({
	code: z
		.string()
		.trim()
		.regex(/^(\d{6}|[a-z0-9]{4}-[a-z0-9]{4}-[a-z0-9]{4})$/i, { message: 'auth.mfa_invalid' })
});

export const facilityForm = z.object({
	code,
	name: required(200),
	kind: facilityKind,
	regency: z.string().trim().max(100, { message: 'common.too_long' }).optional(),
	province: z.string().trim().max(100, { message: 'common.too_long' }).optional()
});

export const adminForm = z
	.object({ username, display_name: required(200), password, password_confirm: z.string() })
	.refine((v) => v.password === v.password_confirm, {
		message: 'form.password_mismatch',
		path: ['password_confirm']
	});

export const unitForm = z.object({ code, name: required(200), kind: unitKind });

export const employeeForm = z.object({
	employee_number: required(40),
	full_name: required(200),
	profession: required(100)
});

/** Rupiah with up to two decimals, kept as a string (never a float). */
export const rupiahAmount = z
	.string()
	.trim()
	.regex(/^\d{1,16}(\.\d{1,2})?$/, { message: 'billing.amount_invalid' });

export const tariffForm = z.object({ code, name: required(200), amount: rupiahAmount });

export const telemetryForm = z.object({
	update_check: z.boolean(),
	register_facility: z.boolean(),
	public_listing: z.boolean(),
	basic_stats: z.boolean(),
	contact_email: z.union([z.literal(''), z.email({ message: 'common.email_invalid' })]).optional()
});

export const userForm = z.object({
	username,
	display_name: required(200),
	temporary_password: password,
	role_ids: z.array(z.string()).min(1, { message: 'iam.roles_required' })
});

export const userUpdateForm = z.object({
	display_name: required(200),
	role_ids: z.array(z.string())
});

export const roleForm = z.object({
	name: required(100),
	permissions: z.array(z.string()).min(1, { message: 'iam.permissions_required' })
});

export const passwordChangeForm = z
	.object({
		current_password: z.string().min(1, { message: 'common.required' }),
		new_password: password,
		new_password_confirm: z.string()
	})
	.refine((v) => v.new_password === v.new_password_confirm, {
		message: 'password.mismatch',
		path: ['new_password_confirm']
	})
	.refine((v) => v.new_password !== v.current_password, {
		message: 'auth.password_unchanged',
		path: ['new_password']
	});

/** First issue per field, as i18n codes: `{ code: 'common.required' }`. */
export function fieldErrors(error: z.ZodError): Record<string, string> {
	const out: Record<string, string> = {};
	for (const issue of error.issues) {
		const key = issue.path.join('.') || '_';
		out[key] ??= issue.message;
	}
	return out;
}
