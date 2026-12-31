<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatDateTime, t } from '@rosela/i18n';
	import { Badge, Button, Card, DataTable, Table } from '@rosela/ui';
	import { onMount } from 'svelte';
	import { api } from '#lib/api.js';
	import FormError from '#lib/components/form-error.svelte';
	import { session } from '#lib/session.svelte.js';

	const facility_id = session.facilityId!;
	let items = $state<Schemas['AuditEvent'][]>([]);
	let failure = $state<string | null>(null);
	let more = $state(true);

	async function load(before?: number) {
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/audit-events', {
			params: { path: { facility_id }, query: { before, limit: 50 } }
		});
		if (!data) {
			failure = errorText(error);
			return;
		}
		items = before ? [...items, ...data.items] : data.items;
		more = data.items.length === 50;
	}
	onMount(() => load());

	const tone = (o: string) => (o === 'success' ? 'success' : o === 'denied' ? 'danger' : 'neutral');
</script>

<h1 class="text-2xl font-extrabold">{t('nav.audit')}</h1>
<p class="text-sm text-muted-foreground">
	Setiap baris terhubung ke baris sebelumnya dengan hash. Periksa keutuhannya dengan
	<code class="rounded bg-muted px-1">roselactl audit-verify</code>.
</p>

<FormError message={failure} />

<Card>
	<DataTable columns={['Waktu', 'Pengguna', 'Aksi', 'Hasil', 'IP']} rows={items}>
		{#snippet row(e)}
			<Table.Cell class="px-3 py-2 whitespace-nowrap">{formatDateTime(e.occurred_at)}</Table.Cell>
			<Table.Cell class="px-3 py-2">{e.actor_username ?? '-'}</Table.Cell>
			<Table.Cell class="px-3 py-2 font-mono text-xs">{e.action}</Table.Cell>
			<Table.Cell class="px-3 py-2"><Badge tone={tone(e.outcome)}>{e.outcome}</Badge></Table.Cell>
			<Table.Cell class="px-3 py-2 font-mono text-xs">{e.ip ?? '-'}</Table.Cell>
		{/snippet}
	</DataTable>
	{#if more && items.length}
		<div class="mt-4">
			<Button variant="outline" onclick={() => load(items.at(-1)?.seq)}>Muat lebih lama</Button>
		</div>
	{/if}
</Card>
