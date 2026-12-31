<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Guarantee letters of Mandiri Inhealth and, for whoever connects it,
     the connection and the codes. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
	import { Button, Card, DataTable, Field, Input, Table } from '@rosela/ui';
	import { resolve } from '$app/paths';
	import { api } from '#lib/api.js';
	import FormError from '#lib/components/form-error.svelte';
	import ViewSwitch from '#lib/components/view-switch.svelte';
	import { formatDate, monthStart, today } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';
	import Settings from './settings.svelte';

	const facility_id = session.facilityId!;
	const issues = session.can('inhealth.letter.manage');
	const connects = session.can('integration.inhealth.manage');
	let view = $state<'letters' | 'settings'>(issues ? 'letters' : 'settings');
	let from = $state(monthStart());
	let to = $state(today());
	let find = $state('');
	let items = $state<Schemas['InhealthLetter'][]>([]);
	let failure = $state<string | null>(null);
	const shown = $derived(
		items.filter((l) =>
			`${l.patient_name} ${l.mrn} ${l.number} ${l.card_number}`
				.toLowerCase()
				.includes(find.trim().toLowerCase())
		)
	);

	$effect(() => {
		const query = { from, to };
		if (!issues) return;
		void api
			.GET('/api/v1/facilities/{facility_id}/inhealth/letters', {
				params: { path: { facility_id }, query }
			})
			.then(({ data, error }) => {
				items = data?.items ?? [];
				failure = error ? errorText(error) : null;
			});
	});
</script>

<div class="flex flex-wrap items-end justify-between gap-3">
	<div>
		<h1 class="text-2xl font-extrabold">{t('nav.inhealth')}</h1>
		<p class="text-sm text-muted-foreground">SJP dibuat dari kunjungan pasien.</p>
	</div>
	{#if issues && connects}
		<ViewSwitch
			bind:value={view}
			views={[
				['letters', 'SJP dan tagihan'],
				['settings', 'Pengaturan']
			]}
			label="Tampilan"
		/>
	{/if}
</div>

{#if view === 'settings'}
	<Settings />
{:else}
	<Card contentClass="grid gap-3">
		<div class="grid gap-3 sm:grid-cols-3">
			<Field label="Dari" id="from"><Input id="from" type="date" bind:value={from} /></Field>
			<Field label="Sampai" id="to"><Input id="to" type="date" bind:value={to} /></Field>
			<Field label="Pasien, nomor SJP atau kartu" id="find">
				<Input id="find" type="search" bind:value={find} />
			</Field>
		</div>
		<FormError message={failure} />
		<DataTable
			columns={['Tanggal', 'Nomor SJP', 'Pasien', 'Pelayanan', 'Badan usaha', '']}
			rows={shown}
			empty="Belum ada SJP pada tanggal ini."
		>
			{#snippet row(l)}
				<Table.Cell class="px-3 py-2">{formatDate(l.served_on)}</Table.Cell>
				<Table.Cell class="px-3 py-2 font-mono">{l.number}</Table.Cell>
				<Table.Cell class="px-3 py-2">
					{l.patient_name}
					<span class="block text-xs text-muted-foreground">{l.mrn} · {l.card_number}</span>
				</Table.Cell>
				<Table.Cell class="px-3 py-2">
					{t(`inhealth.care.${l.care}`)}
					<span class="block text-xs text-muted-foreground">{l.unit_name}</span>
				</Table.Cell>
				<Table.Cell class="px-3 py-2">{l.company ?? '-'}</Table.Cell>
				<Table.Cell class="px-3 py-2 text-right">
					<Button
						size="sm"
						variant="ghost"
						href={resolve('/(app)/inhealth/[letterId]', { letterId: l.id })}
					>
						Tagihan
					</Button>
				</Table.Cell>
			{/snippet}
		</DataTable>
	</Card>
{/if}
