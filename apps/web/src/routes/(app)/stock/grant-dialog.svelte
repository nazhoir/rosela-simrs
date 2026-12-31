<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Goods given to the facility, batch by batch. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText } from '@rosela/i18n';
	import { Dialog, Field, Input, Select } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import { session } from '#lib/session.svelte.js';
	import { blankReceiptLine } from './batches.js';
	import ReceiptLines from './receipt-lines.svelte';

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
	let grant = $state({ store_id: '', party: '', note: '', items: [blankReceiptLine()] });

	function close() {
		open = false;
		failure = null;
	}

	async function save(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const { data, error } = await api.POST('/api/v1/facilities/{facility_id}/pharmacy/grants', {
			params: { path: { facility_id } },
			body: { ...grant, note: grant.note || undefined }
		});
		busy = false;
		if (error) failure = errorText(error);
		else {
			close();
			onsaved(`Hibah ${data.document.number} tersimpan.`);
			grant = { ...grant, party: '', note: '', items: [blankReceiptLine()] };
		}
	}
</script>

<Dialog
	bind:open
	title="Hibah masuk"
	description="Catat obat atau BHP pemberian, dengan perkiraan nilainya. Hibah tidak menjadi utang."
	size="xl"
	error={failure}
	onclose={close}
>
	<form class="grid gap-4" onsubmit={save} novalidate>
		<div class="grid gap-4 sm:grid-cols-2">
			<Field label="Diterima di" id="g-store">
				<Select id="g-store" bind:value={grant.store_id} required>
					<option value="" disabled>Pilih gudang</option>
					{#each stores as s (s.id)}<option value={s.id}>{s.name}</option>{/each}
				</Select>
			</Field>
			<Field label="Pemberi hibah" id="g-party">
				<Input id="g-party" bind:value={grant.party} placeholder="Dinas kesehatan, yayasan" />
			</Field>
		</div>
		<ReceiptLines
			bind:lines={grant.items}
			{drugs}
			priceLabel="Perkiraan harga satuan"
			totalLabel="Perkiraan nilai"
		/>
		<Field label="Catatan" id="g-note"><Input id="g-note" bind:value={grant.note} /></Field>
		<FormActions label="Simpan hibah" loading={busy} oncancel={close} />
	</form>
</Dialog>
