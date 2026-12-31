<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Drugs that go back from the ward to the pharmacy. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText } from '@rosela/i18n';
	import { Dialog, Field, Input } from '@rosela/ui';
	import { page } from '$app/state';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import { session } from '#lib/session.svelte.js';

	let {
		open,
		drugs,
		onclose,
		onsaved
	}: {
		open: boolean;
		/** The drugs with something left. */
		drugs: Schemas['HandedDrug'][];
		onclose: () => void;
		onsaved: (data: Schemas['VisitMedication']) => void;
	} = $props();

	let failure = $state<string | null>(null);
	let busy = $state(false);
	let reason = $state('');
	let quantities = $state<Record<string, string>>({});
	const items = $derived(
		drugs
			.map((d) => ({
				dispense_item_id: d.dispense_item_id!,
				quantity: (quantities[d.dispense_item_id!] ?? '').trim().replace(',', '.')
			}))
			.filter((i) => Number(i.quantity) > 0)
	);

	async function save(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const { data, error } = await api.POST(
			'/api/v1/facilities/{facility_id}/visits/{visit_id}/drug-returns',
			{
				params: { path: { facility_id: session.facilityId!, visit_id: page.params.visitId! } },
				body: { reason, items }
			}
		);
		busy = false;
		if (!data) {
			failure = errorText(error);
			return;
		}
		failure = null;
		reason = '';
		quantities = {};
		onsaved(data);
	}
</script>

<Dialog
	{open}
	title="Retur ke farmasi"
	description="Obat kembali ke batch asalnya dan tagihan berkurang. Racikan tidak bisa diretur."
	error={failure}
	{onclose}
>
	<form class="grid gap-4" onsubmit={save}>
		{#each drugs as d (d.dispense_item_id)}
			<div class="flex flex-wrap items-center gap-2 rounded-lg border px-3 py-2">
				<span class="min-w-40 flex-1 text-sm">
					<span class="font-medium">{d.name}</span>
					<span class="block text-muted-foreground">Sisa {Number(d.left)} {d.unit}</span>
				</span>
				<div class="w-24">
					<Input
						bind:value={
							() => quantities[d.dispense_item_id!] ?? '',
							(v) => (quantities[d.dispense_item_id!] = v)
						}
						inputmode="decimal"
						placeholder="0"
						aria-label="Jumlah retur {d.name}"
					/>
				</div>
			</div>
		{/each}
		<Field label="Alasan" id="return-reason">
			<Input id="return-reason" bind:value={reason} required />
		</Field>
		<FormActions
			label="Simpan retur"
			loading={busy}
			disabled={items.length === 0}
			oncancel={onclose}
		/>
	</form>
</Dialog>
