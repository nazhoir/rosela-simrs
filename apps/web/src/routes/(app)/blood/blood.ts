// SPDX-License-Identifier: AGPL-3.0-or-later
import type { Schemas } from '@rosela/api-client';
import { t } from '@rosela/i18n';
import { dayOf } from '#lib/format.js';

export const groups = ['a', 'b', 'ab', 'o'] as const;

/** A group with its rhesus as it stands on a bag, such as "AB+". */
export function groupText(b: { blood_group: Schemas['BloodGroup']; rhesus: Schemas['Rhesus'] }) {
	return `${t(`blood.group.${b.blood_group}`)}${b.rhesus === 'positive' ? '+' : '−'}`;
}

/** The day some days from today. */
export function inDays(days: number): string {
	return dayOf(new Date(Date.now() + days * 86_400_000));
}
