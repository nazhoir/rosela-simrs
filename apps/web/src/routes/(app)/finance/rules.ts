// SPDX-License-Identifier: AGPL-3.0-or-later
import { t } from '@rosela/i18n';

/** What a posting rule is for: a way of paying or a kind of invoice line. */
export function ruleLabel(key: string): string {
	const [group, code] = key.split('.');
	return group === 'payment'
		? `Bayar: ${t(`payment.method.${code}`)}`
		: `Tagihan: ${t(`line.kind.${code}`)}`;
}
