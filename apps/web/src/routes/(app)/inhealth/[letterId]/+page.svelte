<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The bill of a visit for Mandiri Inhealth, to print or save. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatRupiah, t } from '@rosela/i18n';
	import { Button, Card, DataTable, Table } from '@rosela/ui';
	import { page } from '$app/state';
	import { api } from '#lib/api.js';
	import { downloadCsv, toCsv } from '#lib/browser.js';
	import Facts from '#lib/components/facts.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import { formatDate } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';

	const facility_id = session.facilityId!;
	const letter_id = $derived(page.params.letterId!);
	let bill = $state<Schemas['InhealthBill'] | null>(null);
	let failure = $state<string | null>(null);
	const missing = $derived(bill?.lines.filter((l) => !l.code).length ?? 0);

	$effect(() => {
		void api
			.GET('/api/v1/facilities/{facility_id}/inhealth/letters/{letter_id}/bill', {
				params: { path: { facility_id, letter_id } }
			})
			.then(({ data, error }) => {
				bill = data ?? null;
				failure = error ? errorText(error) : null;
			});
	});

	function save(b: Schemas['InhealthBill']) {
		downloadCsv(
			`tagihan-inhealth-${b.letter.number}.csv`,
			toCsv([
				['Nomor SJP', 'Kode', 'Uraian', 'Jumlah', 'Harga', 'Total'],
				...b.lines.map((l) => [
					b.letter.number,
					l.code,
					l.code_name ?? l.description,
					l.quantity,
					l.price,
					l.amount
				])
			])
		);
	}
</script>

<FormError message={failure} />
{#if bill}
	<div class="flex flex-wrap items-start justify-between gap-3">
		<div>
			<h1 class="text-2xl font-extrabold">Tagihan Inhealth</h1>
			<p class="text-sm text-muted-foreground">SJP {bill.letter.number}</p>
		</div>
		<div class="flex flex-wrap gap-2 print:hidden">
			<Button variant="outline" onclick={() => save(bill!)}>Simpan CSV</Button>
			<Button onclick={() => window.print()}>Cetak</Button>
		</div>
	</div>
	{#if missing}
		<p class="rounded-lg border bg-muted px-4 py-3 text-sm print:hidden">
			{missing} baris belum punya kode Inhealth. Tambahkan kodenya di Pengaturan sebelum menagih.
		</p>
	{/if}
	<Card>
		<Facts
			items={[
				['Peserta', `${bill.letter.member_name} (${bill.letter.card_number})`],
				['No. RM', bill.letter.mrn],
				['Tanggal pelayanan', formatDate(bill.letter.served_on)],
				['Pelayanan', t(`inhealth.care.${bill.letter.care}`)],
				['Unit', bill.letter.unit_name],
				['Diagnosis', bill.letter.diagnosis_code],
				['Produk', bill.letter.plan],
				['Badan usaha', bill.letter.company]
			]}
		/>
	</Card>
	<Card contentClass="grid gap-3">
		<DataTable
			columns={['Kode', 'Uraian', 'Jumlah', 'Harga', 'Total']}
			rows={bill.lines}
			empty="Belum ada tagihan."
		>
			{#snippet row(l)}
				<Table.Cell class="px-3 py-2 {l.code ? 'font-mono' : 'text-muted-foreground'}">
					{l.code ?? 'Belum ada'}
				</Table.Cell>
				<Table.Cell class="px-3 py-2">{l.description}</Table.Cell>
				<Table.Cell class="px-3 py-2 tabular-nums">{Number(l.quantity)}</Table.Cell>
				<Table.Cell class="px-3 py-2 tabular-nums">{formatRupiah(l.price)}</Table.Cell>
				<Table.Cell class="px-3 py-2 tabular-nums">{formatRupiah(l.amount)}</Table.Cell>
			{/snippet}
		</DataTable>
		<p class="text-right font-bold">Total {formatRupiah(bill.total)}</p>
	</Card>
{/if}
