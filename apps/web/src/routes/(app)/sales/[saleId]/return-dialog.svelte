<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Goods a buyer brings back. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
	import { Dialog, Field, Input, Select } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import { session } from '#lib/session.svelte.js';

	let {
		open,
		detail,
		onclose,
		onsaved
	}: {
		open: boolean;
		detail: Schemas['SaleDetail'];
		onclose: () => void;
		onsaved: (sale: Schemas['SaleDetail']) => void;
	} = $props();

	let quantities = $state<Record<string, string>>({});
	let reason = $state('');
	let method = $state<Schemas['MoneyMethod']>('cash');
	let reference = $state('');
	let failure = $state<string | null>(null);
	let busy = $state(false);

	const returnable = $derived(
		detail.items.filter((i) => !i.compound && Number(i.quantity) > Number(i.returned))
	);
	const items = $derived(
		returnable
			.map((i) => ({
				sale_item_id: i.id,
				quantity: (quantities[i.id] ?? '').trim().replace(',', '.')
			}))
			.filter((i) => Number(i.quantity) > 0)
	);
	/** Some of it was paid, so money may have to go back. */
	const paidPart = $derived(
		Number(detail.sale.owed) < Number(detail.sale.total) - Number(detail.sale.returned)
	);

	async function save(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const { data, error } = await api.POST(
			'/api/v1/facilities/{facility_id}/pharmacy/sales/{sale_id}/returns',
			{
				params: { path: { facility_id: session.facilityId!, sale_id: detail.sale.id } },
				body: {
					reason,
					items,
					method: paidPart ? method : undefined,
					reference: method === 'cash' ? undefined : reference
				}
			}
		);
		busy = false;
		if (!data) {
			failure = errorText(error);
			return;
		}
		failure = null;
		quantities = {};
		reason = '';
		onsaved(data);
	}
</script>

<Dialog
	{open}
	title="Retur dari pembeli"
	description="Barang kembali ke batch asalnya. Piutang berkurang lebih dulu, sisanya dikembalikan."
	error={failure}
	{onclose}
>
	<form class="grid gap-4" onsubmit={save}>
		{#each returnable as i (i.id)}
			<div class="flex flex-wrap items-center gap-2 rounded-lg border px-3 py-2">
				<span class="min-w-40 flex-1 text-sm">
					<span class="font-medium">{i.drug_name}</span>
					<span class="block text-muted-foreground">
						Terjual {Number(i.quantity) - Number(i.returned)}
						{i.unit}
					</span>
				</span>
				<div class="w-24">
					<Input
						bind:value={() => quantities[i.id] ?? '', (v) => (quantities[i.id] = v)}
						inputmode="decimal"
						placeholder="0"
						aria-label="Jumlah retur {i.drug_name}"
					/>
				</div>
			</div>
		{/each}
		<Field label="Alasan" id="return-reason">
			<Input id="return-reason" bind:value={reason} required />
		</Field>
		{#if paidPart}
			<Field label="Uang dikembalikan lewat" id="return-method">
				<Select id="return-method" bind:value={method}>
					{#each ['cash', 'edc', 'transfer'] as const as m (m)}
						<option value={m}>{t(`payment.method.${m}`)}</option>
					{/each}
				</Select>
			</Field>
			{#if method !== 'cash'}
				<Field label="Referensi" id="return-reference">
					<Input id="return-reference" bind:value={reference} required />
				</Field>
			{/if}
		{/if}
		<FormActions
			label="Simpan retur"
			loading={busy}
			disabled={items.length === 0}
			oncancel={onclose}
		/>
	</form>
</Dialog>
