<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Takes in invoices that a supplier's messenger brings. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatRupiah } from '@rosela/i18n';
	import { Dialog, Field, Input, Textarea } from '@rosela/ui';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import { today } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';

	let open = $state(false);
	let rows = $state<Schemas['Payable'][]>([]);
	let handed_by = $state('');
	let lodged_on = $state(today());
	let note = $state('');
	let failure = $state<string | null>(null);
	let busy = $state(false);

	export function start(chosen: Schemas['Payable'][]) {
		rows = chosen;
		handed_by = note = '';
		lodged_on = today();
		failure = null;
		open = true;
	}

	async function save(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const { data, error } = await api.POST('/api/v1/facilities/{facility_id}/invoice-lodgings', {
			params: { path: { facility_id: session.facilityId! } },
			body: {
				supplier_id: rows[0]!.supplier_id!,
				payable_ids: rows.map((r) => r.id),
				handed_by,
				lodged_on,
				note: note || undefined
			}
		});
		busy = false;
		failure = data ? null : errorText(error);
		if (!data) return;
		open = false;
		await goto(resolve('/(app)/payables/lodgings/[lodgingId]', { lodgingId: data.lodging.id }));
	}
</script>

<Dialog bind:open title="Terima titipan faktur {rows[0]?.owed_to ?? ''}" error={failure}>
	<form class="grid gap-4" onsubmit={save}>
		<ul class="grid gap-1 text-sm">
			{#each rows as r (r.id)}
				<li class="flex justify-between gap-3">
					<span>Faktur {r.invoice_no ?? r.number}</span>
					<span class="tabular-nums">{formatRupiah(r.amount)}</span>
				</li>
			{/each}
		</ul>
		<div class="grid gap-4 sm:grid-cols-2">
			<Field label="Diantar oleh" id="lodge-by">
				<Input id="lodge-by" bind:value={handed_by} required />
			</Field>
			<Field label="Tanggal" id="lodge-day">
				<Input id="lodge-day" type="date" max={today()} bind:value={lodged_on} required />
			</Field>
		</div>
		<Field label="Catatan (opsional)" id="lodge-note">
			<Textarea id="lodge-note" rows={2} bind:value={note} />
		</Field>
		<FormActions label="Buat tanda terima" loading={busy} oncancel={() => (open = false)} />
	</form>
</Dialog>
