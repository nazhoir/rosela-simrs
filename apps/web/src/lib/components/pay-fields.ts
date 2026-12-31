// SPDX-License-Identifier: AGPL-3.0-or-later
import type { Schemas } from '@rosela/api-client';
import { today } from '#lib/format.js';

export type Pay = {
	day: string;
	method: Schemas['PayMethod'];
	/** The cash account; empty for that of the method's posting rule. */
	account_id: string;
	reference: string;
};

export const newPay = (method: Schemas['PayMethod'] = 'transfer'): Pay => ({
	day: today(),
	method,
	account_id: '',
	reference: ''
});

/** The fields every request shares, with nothing for what was left empty. */
export const payBody = (p: Pay) => ({
	method: p.method,
	account_id: p.account_id || null,
	reference: p.reference || undefined
});
