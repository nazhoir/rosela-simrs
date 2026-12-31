// SPDX-License-Identifier: AGPL-3.0-or-later
import { t } from '@rosela/i18n';

/** What a posting rule is for: a way of paying, a kind of invoice line, or
    something else that is journalised. */
export function ruleLabel(key: string): string {
	const [group, code] = key.split('.');
	if (group === 'payment') return `Bayar: ${t(`payment.method.${code}`)}`;
	if (group === 'line') return `Tagihan: ${t(`line.kind.${code}`)}`;
	return t(`rule.${key}`);
}

/** The kinds of account a posting rule may point to, as the server checks. */
export function ruleAccounts(key: string): string[] {
	if (key === 'payment.deposit') return ['liability'];
	if (key === 'fee.expense') return ['expense'];
	if (key.startsWith('fee.')) return ['liability'];
	if (key === 'payable.supplier' || key === 'payable.other') return ['liability'];
	if (['line.discount', 'receivable.difference', 'payable.difference'].includes(key))
		return ['revenue', 'expense'];
	if (key.startsWith('purchase.')) return ['asset', 'expense'];
	if (key === 'receivable.loan' || key.startsWith('payment.')) return ['asset'];
	return ['revenue'];
}
