<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The vaccines and diets in use here and the codes SATUSEHAT has for them. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText } from '@rosela/i18n';
	import { Button, Card, DataTable, Dialog, Field, Input, Select, Table } from '@rosela/ui';
	import { onMount } from 'svelte';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import { session } from '#lib/session.svelte.js';

	let { canManage }: { canManage: boolean } = $props();
	const facility_id = session.facilityId!;
	let terms = $state<Schemas['SatusehatTerms']>({ items: [], diets: [] });
	let editing = $state<Schemas['SatusehatTerm'] | null>(null);
	let code = $state('');
	let failure = $state<string | null>(null);
	let busy = $state(false);

	async function load() {
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/satusehat/terms', {
			params: { path: { facility_id } }
		});
		if (data) terms = data;
		else failure = errorText(error);
	}
	onMount(() => void load());

	const shown = (x: Schemas['SatusehatTerm']) =>
		terms.diets.find((d) => x.kind === 'diet' && d.code === x.code)?.name ?? x.code;

	function edit(x: Schemas['SatusehatTerm']) {
		failure = null;
		code = x.code ?? '';
		editing = x;
	}

	async function save(e: SubmitEvent) {
		e.preventDefault();
		if (!editing) return;
		busy = true;
		const { error } = await api.PUT('/api/v1/facilities/{facility_id}/satusehat/terms', {
			params: { path: { facility_id } },
			body: { kind: editing.kind, local: editing.local, code: code.trim() || undefined }
		});
		busy = false;
		if (error) {
			failure = errorText(error);
			return;
		}
		failure = null;
		editing = null;
		await load();
	}
</script>

<Card
	title="Padanan vaksin dan diet"
	description="Imunisasi dikirim setelah vaksinnya punya kode KFA. Diet tanpa padanan tidak ikut dikirim."
	contentClass="grid gap-3"
>
	<FormError message={editing ? null : failure} />
	<DataTable
		columns={['Jenis', 'Nama di sini', 'Di SATUSEHAT', '']}
		rows={terms.items}
		empty="Belum ada vaksin atau diet yang dipakai."
	>
		{#snippet row(x)}
			<Table.Cell class="px-3 py-2">{x.kind === 'vaccine' ? 'Vaksin' : 'Diet'}</Table.Cell>
			<Table.Cell class="px-3 py-2 font-medium">{x.name}</Table.Cell>
			<Table.Cell class="px-3 py-2 {x.code ? '' : 'text-muted-foreground'}">
				{shown(x) ?? 'Belum diisi'}
			</Table.Cell>
			<Table.Cell class="px-3 py-2 text-right">
				{#if canManage}
					<Button size="sm" variant="ghost" onclick={() => edit(x)}>Ubah</Button>
				{/if}
			</Table.Cell>
		{/snippet}
	</DataTable>
</Card>

<Dialog
	open={!!editing}
	title="Padanan {editing?.name ?? ''}"
	size="sm"
	error={failure}
	onclose={() => {
		editing = null;
		failure = null;
	}}
>
	<form class="grid gap-4" onsubmit={save}>
		{#if editing?.kind === 'diet'}
			<Field label="Diet di SATUSEHAT" id="term-code">
				<Select id="term-code" bind:value={code}>
					<option value="">Tidak ada padanan</option>
					{#each terms.diets as d (d.code)}<option value={d.code}>{d.name}</option>{/each}
				</Select>
			</Field>
		{:else}
			<Field
				label="Kode KFA"
				id="term-code"
				hint="Delapan angka dari KFA Browser, sesuai produk yang dipakai. Kosongkan untuk menghapus."
			>
				<Input id="term-code" inputmode="numeric" maxlength={8} bind:value={code} />
			</Field>
		{/if}
		<FormActions loading={busy} oncancel={() => (editing = null)} />
	</form>
</Dialog>
