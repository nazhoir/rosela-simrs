// SPDX-License-Identifier: AGPL-3.0-or-later
/**
 * Lines for the counter's receipt printer, in the markup of
 * `crates/escpos`: `# ` big, `## ` heading, `^ ` centred, `* ` bold,
 * `---` rule, `|barcode:` CODE128. Patient data printed is what the
 * patient takes home: no NIK, no diagnosis.
 */
import { formatRupiah } from '@rosela/i18n';

type Ticket = {
	facility: string;
	unit_name: string;
	queue_code: string;
	mrn: string;
	patient_name: string;
	practitioner_name?: string | null;
	payer_label: string;
	date_label: string;
	sep_number?: string | null;
};

export function ticketLines(t: Ticket): string[] {
	const lines = [
		`## ${t.facility}`,
		`^ Nomor antrean ${t.unit_name}`,
		`# ${t.queue_code}`,
		'---',
		`No. RM  : ${t.mrn}`,
		`Pasien  : ${t.patient_name}`,
		`Dokter  : ${t.practitioner_name ?? '-'}`,
		`Penjamin: ${t.payer_label}`,
		`Tanggal : ${t.date_label}`
	];
	if (t.sep_number) lines.push(`No. SEP : ${t.sep_number}`);
	lines.push('---', '^ Simpan tiket ini sampai dipanggil.');
	return lines;
}

/** A patient card: the record number as a barcode the desk can scan. */
export function cardLines(facility: string, mrn: string, name: string): string[] {
	return [
		`## ${facility}`,
		'^ Kartu berobat',
		'---',
		`* ${name}`,
		`No. RM ${mrn}`,
		`|barcode:${mrn}`
	];
}

type Receipt = {
	facility: string;
	number: string;
	patient_name: string;
	mrn: string;
	paid_at: string;
	lines: { description: string; quantity: string; amount: string }[];
	total: string;
	method_label: string;
	tendered?: string | null;
	change?: string | null;
};

export function receiptLines(r: Receipt): string[] {
	const out = [
		`## ${r.facility}`,
		'^ Kuitansi',
		`No. ${r.number}`,
		`${r.patient_name} (${r.mrn})`,
		r.paid_at,
		'---'
	];
	for (const l of r.lines) {
		const qty = Number(l.quantity);
		out.push(`${l.description}${qty !== 1 ? ` x${qty}` : ''}`, `  ${formatRupiah(l.amount)}`);
	}
	out.push('---', `* Total ${formatRupiah(r.total)}`, `Dibayar: ${r.method_label}`);
	if (r.tendered) out.push(`Diterima ${formatRupiah(r.tendered)}`);
	if (r.change) out.push(`Kembali ${formatRupiah(r.change)}`);
	out.push('---', '^ Terima kasih.');
	return out;
}
