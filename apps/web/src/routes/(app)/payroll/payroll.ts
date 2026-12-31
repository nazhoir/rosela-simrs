// SPDX-License-Identifier: AGPL-3.0-or-later
import type { Schemas } from '@rosela/api-client';

export const payrollTones: Record<Schemas['PayrollStatus'], 'primary' | 'success' | 'danger'> = {
	draft: 'primary',
	paid: 'success',
	voided: 'danger'
};

const months = new Intl.DateTimeFormat('id-ID', {
	month: 'long',
	year: 'numeric',
	timeZone: 'UTC'
});

/** "2026-12-01" as "Desember 2026". */
export const formatMonth = (day: string) => months.format(new Date(`${day}T00:00:00Z`));
