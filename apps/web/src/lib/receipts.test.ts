// SPDX-License-Identifier: AGPL-3.0-or-later
import { describe, expect, test } from 'bun:test';
import { cardLines, receiptLines, ticketLines } from './receipts';
import { scanReader } from './scanner';

describe('receipt lines', () => {
	test('a queue ticket has the big number and no NIK', () => {
		const lines = ticketLines({
			facility: 'RS Contoh',
			unit_name: 'Poli Penyakit Dalam',
			queue_code: 'PD-015',
			mrn: '00-12-48-35',
			patient_name: 'Lina Contoh',
			payer_label: 'BPJS',
			date_label: '24 Des 2026',
			sep_number: '0301R0011226V000001'
		});
		expect(lines).toContain('# PD-015');
		expect(lines).toContain('No. SEP : 0301R0011226V000001');
		expect(lines.join('\n')).not.toContain('NIK');
	});

	test('a card carries the record number as a barcode', () => {
		expect(cardLines('RS Contoh', '00-12-48-35', 'Lina')).toContain('|barcode:00-12-48-35');
	});

	test('a receipt lists lines and the total', () => {
		const lines = receiptLines({
			facility: 'RS Contoh',
			number: 'KW-1',
			patient_name: 'Lina',
			mrn: '00-12-48-35',
			paid_at: '24 Des 2026 09.00',
			lines: [{ description: 'Konsultasi', quantity: '1.00', amount: '50000.00' }],
			total: '50000.00',
			method_label: 'Tunai',
			tendered: '100000.00',
			change: '50000.00'
		});
		expect(lines).toContain('Konsultasi');
		expect(lines.some((l) => l.startsWith('* Total'))).toBe(true);
	});
});

describe('barcode scanner', () => {
	test('a fast burst ending in Enter is a scan', () => {
		const r = scanReader();
		let out: string | null = null;
		[...'00-12-48-35'].forEach((k, i) => (out = r.key(k, 1000 + i * 5)));
		expect(out).toBeNull();
		expect(r.key('Enter', 1060)).toBe('00-12-48-35');
	});

	test('slow typing is not a scan', () => {
		const r = scanReader();
		[...'123456'].forEach((k, i) => r.key(k, 1000 + i * 200));
		expect(r.key('Enter', 2300)).toBeNull();
	});
});
