<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Drugs and supplies used for a patient without a prescription. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText } from '@rosela/i18n';
	import { Button, Dialog, Field, Input } from '@rosela/ui';
	import { page } from '$app/state';
	import { api } from '#lib/api.js';
	import CodeSearch from '#lib/components/code-search.svelte';
	import FormActions from '#lib/components/form-actions.svelte';
	import { given } from '#lib/forms.js';
	import { session } from '#lib/session.svelte.js';

	let {
		open,
		onclose,
		onsaved
	}: {
		open: boolean;
		onclose: () => void;
		onsaved: (data: Schemas['VisitMedication']) => void;
	} = $props();

	const facility_id = session.facilityId!;
	let failure = $state<string | null>(null);
	let busy = $state(false);
	let lines = $state<{ drug: Schemas['Drug']; quantity: string }[]>([]);
	let note = $state('');

	async function search(q: string) {
		const { data } = await api.GET('/api/v1/facilities/{facility_id}/drugs', {
			params: { path: { facility_id }, query: { q } }
		});
		return data?.items ?? [];
	}

	async function save(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const { data, error } = await api.POST(
			'/api/v1/facilities/{facility_id}/visits/{visit_id}/drugs-used',
			{
				params: { path: { facility_id, visit_id: page.params.visitId! } },
				body: {
					note: given(note),
					items: lines.map((l) => ({
						drug_id: l.drug.id,
						quantity: l.quantity.trim().replace(',', '.')
					}))
				}
			}
		);
		busy = false;
		if (!data) {
			failure = errorText(error);
			return;
		}
		failure = null;
		lines = [];
		note = '';
		onsaved(data);
	}
</script>

<Dialog
	{open}
	title="Pakai obat atau BMHP"
	description="Untuk yang dipakai langsung di unit, seperti infus set. Obat dengan resep tetap lewat farmasi."
	error={failure}
	{onclose}
>
	<form class="grid gap-4" onsubmit={save}>
		<CodeSearch
			inline
			id="use-drug"
			label="Cari obat atau BMHP"
			{search}
			pick={(d) => {
				if (!lines.some((l) => l.drug.id === d.id)) lines = [...lines, { drug: d, quantity: '1' }];
			}}
			key={(d) => d.id}
		>
			{#snippet item(d)}{d.name} {d.strength ?? ''}{/snippet}
		</CodeSearch>
		{#each lines as line (line.drug.id)}
			<div class="flex flex-wrap items-center gap-2 rounded-lg border px-3 py-2">
				<span class="min-w-40 flex-1 text-sm font-medium">
					{line.drug.name}
					{line.drug.strength ?? ''}
				</span>
				<div class="w-24">
					<Input
						bind:value={line.quantity}
						inputmode="decimal"
						aria-label="Jumlah {line.drug.name}"
					/>
				</div>
				<span class="text-sm text-muted-foreground">{line.drug.unit}</span>
				<Button size="sm" variant="ghost" onclick={() => (lines = lines.filter((l) => l !== line))}>
					Hapus
				</Button>
			</div>
		{/each}
		<Field label="Catatan" id="use-note"><Input id="use-note" bind:value={note} /></Field>
		<FormActions
			label="Simpan pemakaian"
			loading={busy}
			disabled={lines.length === 0}
			oncancel={onclose}
		/>
	</form>
</Dialog>
