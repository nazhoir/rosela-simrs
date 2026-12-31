<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Moves batches from one store to another. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText } from '@rosela/i18n';
	import { Dialog, Field, Input, Select } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import { session } from '#lib/session.svelte.js';
	import BatchLines from './batch-lines.svelte';
	import type { PickLine } from './batches.js';

	let {
		open = $bindable(),
		stores,
		drugs,
		onsaved
	}: {
		open: boolean;
		/** The stores in use. */
		stores: Schemas['Store'][];
		drugs: Schemas['Drug'][];
		onsaved: (message: string) => void;
	} = $props();

	const facility_id = session.facilityId!;
	let failure = $state<string | null>(null);
	let busy = $state(false);
	let transfer = $state({ from_store_id: '', to_store_id: '', note: '' });
	let lines = $state<PickLine[]>([]);
	function close() {
		open = false;
		failure = null;
	}

	async function saveTransfer(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const { data, error } = await api.POST('/api/v1/facilities/{facility_id}/pharmacy/transfers', {
			params: { path: { facility_id } },
			body: {
				...transfer,
				note: transfer.note || undefined,
				items: lines.map((l) => ({ batch_id: l.lot.batch_id, quantity: l.quantity }))
			}
		});
		busy = false;
		if (error) failure = errorText(error);
		else {
			lines = [];
			close();
			onsaved(`Mutasi ${data.document.number} tersimpan.`);
		}
	}
</script>

<Dialog
	bind:open
	title="Mutasi antar gudang"
	description="Pindahkan batch dari gudang ke depo. Stok langsung berkurang di asal dan bertambah di tujuan."
	size="lg"
	error={failure}
	onclose={close}
>
	<form class="grid gap-4" onsubmit={saveTransfer} novalidate>
		<div class="grid gap-4 sm:grid-cols-2">
			<Field label="Dari" id="t-from">
				<Select id="t-from" bind:value={transfer.from_store_id} onchange={() => (lines = [])}>
					<option value="" disabled>Pilih gudang asal</option>
					{#each stores as s (s.id)}<option value={s.id}>{s.name}</option>{/each}
				</Select>
			</Field>
			<Field label="Ke" id="t-to">
				<Select id="t-to" bind:value={transfer.to_store_id}>
					<option value="" disabled>Pilih gudang tujuan</option>
					{#each stores.filter((s) => s.id !== transfer.from_store_id) as s (s.id)}
						<option value={s.id}>{s.name}</option>
					{/each}
				</Select>
			</Field>
		</div>
		<BatchLines
			bind:lines
			store_id={transfer.from_store_id}
			{drugs}
			label="Dipindahkan"
			id="t-drug"
		/>
		<Field label="Catatan" id="t-note"><Input id="t-note" bind:value={transfer.note} /></Field>
		<FormActions
			label="Simpan mutasi"
			loading={busy}
			disabled={lines.length === 0}
			oncancel={close}
		/>
	</form>
</Dialog>
