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

export const facilityTimeZone = z.enum(['wib', 'wita', 'wit']);

export const facilityForm = z.object({
	code,
	name: required(200),
	kind: facilityKind,
	time_zone: facilityTimeZone.default('wib'),
	regency: z.string().trim().max(100, { message: 'common.too_long' }).optional(),
	province: z.string().trim().max(100, { message: 'common.too_long' }).optional()
});

export const adminForm = z
	.object({ username, display_name: required(200), password, password_confirm: z.string() })
	.refine((v) => v.password === v.password_confirm, {
		message: 'form.password_mismatch',
		path: ['password_confirm']
	});

const optionalText = (max: number) =>
	z
		.string()
		.trim()
		.max(max, { message: 'common.too_long' })
		.optional()
		.transform((v) => (v ? v : undefined));

export const unitForm = z.object({
	code,
	name: required(200),
	kind: unitKind,
	queue_prefix: z
		.string()
		.trim()
		.transform((v) => v.toUpperCase())
		.pipe(
			z.union([
				z.literal(''),
				z.string().regex(/^[A-Z]{1,4}$/, { message: 'visit.queue_prefix_invalid' })
			])
		)
		.optional()
		.transform((v) => (v ? v : undefined))
});

export const practitionerKind = z.enum([
	'doctor',
	'specialist',
	'dentist',
	'nurse',
	'midwife',
	'pharmacist',
	'other'
]);

/** A 16-digit NIK, or empty. */
export const optionalNik = z
	.string()
	.trim()
	.transform((v) => v.replace(/\s/g, ''))
	.pipe(z.union([z.literal(''), z.string().regex(/^\d{16}$/, { message: 'patient.nik_invalid' })]))
	.optional()
	.transform((v) => (v ? v : undefined));

export const employeeForm = z.object({
	employee_number: required(40),
	full_name: required(200),
	profession: required(100),
	practitioner_kind: z
		.union([z.literal(''), practitionerKind])
		.optional()
		.transform((v) => (v ? v : undefined)),
	nik: optionalNik
});

export const scheduleForm = z
	.object({
		unit_id: z.string().min(1, { message: 'common.required' }),
		employee_id: z.string().min(1, { message: 'common.required' }),
		weekday: z.coerce.number().int().min(1).max(7),
		starts_at: z.string().regex(/^\d{2}:\d{2}$/, { message: 'common.required' }),
		ends_at: z.string().regex(/^\d{2}:\d{2}$/, { message: 'common.required' }),
		quota: z
			.union([
				z.literal(''),
				z.coerce.number().int().positive({ message: 'schedule.quota_invalid' })
			])
			.optional()
			.transform((v) => (v === '' || v === undefined ? undefined : v))
	})
	.refine((v) => v.ends_at > v.starts_at, {
		message: 'schedule.time_invalid',
		path: ['ends_at']
	});

const optionalEnum = <T extends readonly [string, ...string[]]>(values: T) =>
	z
		.union([z.literal(''), z.enum(values)])
		.optional()
		.transform((v) => (v ? v : undefined));

const phone = z
	.string()
	.trim()
	.pipe(
		z.union([
			z.literal(''),
			z.string().regex(/^\+?[\d\s()-]{8,20}$/, { message: 'patient.phone_invalid' })
		])
	)
	.optional()
	.transform((v) => (v ? v : undefined));

/** Patient identity (Permenkes 24/2022 article 14). */
export const patientForm = z
	.object({
		nik: optionalNik,
		nik_absent_reason: optionalEnum([
			'newborn',
			'foreign_national',
			'unidentified',
			'not_recorded'
		] as const),
		other_identifier: optionalText(64),
		full_name: required(200),
		birth_place: optionalText(100),
		birth_date: z.string().regex(/^\d{4}-\d{2}-\d{2}$/, { message: 'patient.birth_date_invalid' }),
		sex: z.enum(['male', 'female', 'unknown'], { message: 'common.required' }),
		religion: optionalEnum([
			'islam',
			'protestant',
			'catholic',
			'hindu',
			'buddhist',
			'confucian',
			'other'
		] as const),
		occupation: optionalText(100),
		education: optionalEnum([
			'none',
			'primary',
			'junior_high',
			'senior_high',
			'diploma',
			'bachelor',
			'master',
			'doctorate'
		] as const),
		marital_status: optionalEnum(['single', 'married', 'divorced', 'widowed'] as const),
		phone,
		address: optionalText(300),
		village: optionalText(100),
		district: optionalText(100),
		regency: optionalText(100),
		province: optionalText(100),
		mother_name: optionalText(200),
		emergency_name: optionalText(200),
		emergency_phone: phone
	})
	.refine((v) => v.nik || v.nik_absent_reason, {
		message: 'patient.nik_required',
		path: ['nik']
	})
	.refine((v) => !(v.nik && v.nik_absent_reason), {
		message: 'patient.nik_reason_with_nik',
		path: ['nik_absent_reason']
	})
	.refine((v) => v.nik_absent_reason !== 'foreign_national' || v.other_identifier, {
		message: 'patient.passport_required',
		path: ['other_identifier']
	});

/** Rupiah with up to two decimals, kept as a string (never a float). */
export const rupiahAmount = z
	.string()
	.trim()
	.regex(/^\d{1,16}(\.\d{1,2})?$/, { message: 'billing.amount_invalid' });

export const tariffForm = z.object({ code, name: required(200), amount: rupiahAmount });

export const drugFormKind = z.enum([
	'tablet',
	'capsule',
	'syrup',
	'suspension',
	'injection',
	'infusion',
	'cream',
	'ointment',
	'drops',
	'inhaler',
	'suppository',
	'powder',
	'other'
]);

/** A quantity of stock: positive, at most two decimals. */
export const stockQuantity = z
	.string()
	.trim()
	.regex(/^\d{1,10}(\.\d{1,2})?$/, { message: 'stock.quantity_invalid' });

export const drugKind = z.enum(['drug', 'supply', 'device']);

/** Golongan obat: who may get a drug and how. */
export const drugClass = z.enum([
	'otc',
	'limited_otc',
	'prescription',
	'psychotropic',
	'narcotic',
	'precursor',
	'traditional'
]);

/** A drug of the facility's formulary, with its minimum stock. */
export const drugForm = z.object({
	code,
	name: required(200),
	generic_name: optionalText(200),
	form: drugFormKind,
	strength: optionalText(60),
	unit: required(30),
	price: rupiahAmount,
	kfa_code: optionalText(30),
	min_stock: stockQuantity.optional().or(z.literal('').transform(() => undefined)),
	kind: drugKind.default('drug'),
	drug_class: drugClass.optional().or(z.literal('').transform(() => undefined)),
	category: optionalText(100),
	manufacturer: optionalText(200),
	purchase_unit: optionalText(40),
	per_purchase: stockQuantity.optional().or(z.literal('').transform(() => undefined)),
	high_alert: z.boolean().default(false),
	payers: z.array(z.enum(['self_pay', 'bpjs'])).default([])
});

export const storeKind = z.enum(['warehouse', 'dispensary']);

export const storeForm = z.object({
	code,
	name: required(120),
	kind: storeKind,
	serves_outpatient: z.boolean()
});

export const supplierForm = z.object({
	code,
	name: required(200),
	phone: optionalText(40),
	address: optionalText(500)
});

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
	role_ids: z.array(z.string()).min(1, { message: 'iam.roles_required' }),
	employee_id: z.string().nullable().optional()
});

export const userUpdateForm = z.object({
	display_name: required(200),
	role_ids: z.array(z.string()),
	employee_id: z.string().nullable().optional()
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
