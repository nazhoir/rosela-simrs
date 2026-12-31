<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
	import { Button, Card, DataTable, Input, Table } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormError from '#lib/components/form-error.svelte';

	let q = $state('');
	let items = $state<Schemas['Icd10Code'][]>([]);
	let searched = $state(false);
	let failure = $state<string | null>(null);

	async function search(e: SubmitEvent) {
		e.preventDefault();
		failure = null;
		const { data, error } = await api.GET('/api/v1/terminology/icd10', {
			params: { query: { q } }
		});
		searched = true;
		if (data) items = data.items;
		else failure = errorText(error);
	}
</script>

<h1 class="text-2xl font-extrabold">{t('nav.icd10')}</h1>
<p class="text-sm text-muted-foreground">
	Data ICD-10 tidak ikut di repo. Admin mengimpornya dari sumber resmi dengan
	<code class="rounded bg-muted px-1">roselactl import-icd10</code>.
</p>

<Card>
	<form class="mb-4 flex gap-2" onsubmit={search}>
		<Input
			class="max-w-md"
			placeholder="Kode (J06) atau kata dalam deskripsi"
			bind:value={q}
			aria-label="Cari ICD-10"
		/>
		<Button type="submit">{t('action.search')}</Button>
	</form>
	<FormError message={failure} />
	{#if searched}
		<DataTable columns={['Kode', 'Deskripsi']} rows={items} empty="Tidak ada kode yang cocok.">
			{#snippet row(x)}
				<Table.Cell class="px-3 py-2 font-mono text-xs">{x.code}</Table.Cell>
				<Table.Cell class="px-3 py-2">{x.display}</Table.Cell>
			{/snippet}
		</DataTable>
	{/if}
</Card>
