// SPDX-License-Identifier: AGPL-3.0-or-later
import type { Schemas } from '@rosela/api-client';
import { t } from '@rosela/i18n';

export const statuses = ['received', 'testing', 'verified', 'released', 'refused'] as const;
export const statusTones = {
	received: 'neutral',
	testing: 'primary',
	verified: 'primary',
	released: 'success',
	refused: 'danger'
} as const;

const local = (v: string) => v.replace('.', ',');

/** A limit as a certificate prints it: "6,5 - 8,5", "maks. 50". */
export function limitText(
	l: Pick<Schemas['EnvTest'], 'lower_limit' | 'upper_limit' | 'expected'>
): string {
	if (l.expected) return l.expected;
	if (l.lower_limit && l.upper_limit) return `${local(l.lower_limit)} - ${local(l.upper_limit)}`;
	if (l.upper_limit) return `maks. ${local(l.upper_limit)}`;
	if (l.lower_limit) return `min. ${local(l.lower_limit)}`;
	return '-';
}

/** What came of a sample's tests in a few words. */
export function outcome(s: Schemas['EnvSample']): string {
	if (s.status === 'testing') return `${s.tested} dari ${s.tests} diuji`;
	if (s.status !== 'verified' && s.status !== 'released') return '';
	return s.failed ? `${s.failed} di luar baku mutu` : 'Memenuhi baku mutu';
}

export const categoryText = (c: Schemas['EnvCategory']) => t(`envlab.category.${c}`);
