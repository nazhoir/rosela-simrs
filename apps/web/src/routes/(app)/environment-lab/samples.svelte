<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The samples of a period, with how far each has come. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatRupiah, t } from '@rosela/i18n';
	import {
		Badge,
		Button,
		Card,
		Checkbox,
		DataTable,
		Field,
		Input,
		Select,
		Table
	} from '@rosela/ui';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { api } from '#lib/api.js';
	import FormError from '#lib/components/form-error.svelte';
	import { formatDate, monthStart, today } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';
	import { outcome, statuses, statusTones } from './envlab.js';
	import SampleDialog from './sample-dialog.svelte';

	const facility_id = session.facilityId!;
	let status = $state<Schemas['EnvStatus'] | ''>('');
	let from = $state(monthStart());
	let to = $state(today());
	let unpaid = $state(false);
	let rows = $state<Schemas['EnvSample'][]>([]);
	let failure = $state<string | null>(null);
	let adding = $state(false);

	$effect(() => {
		const query = { status: status || undefined, unpaid: unpaid || undefined, from, to };
		api
			.GET('/api/v1/facilities/{facility_id}/env-lab/samples', {
				params: { path: { facility_id }, query }
			})
			.then(({ data, error }) => {
				rows = data?.items ?? [];
				failure = data ? null : errorText(error);
			});
	});

	const open = (id: string) => goto(resolve('/(app)/environment-lab/[sampleId]', { sampleId: id }));
	const late = (s: Schemas['EnvSample']) =>
		s.due_on != null && s.due_on < today() && (s.status === 'testing' || s.status === 'verified');
</script>

<FormError message={failure} />
<Card>
	<div class="mb-3 flex flex-wrap items-end gap-3">
		<Field label="Diterima dari" id="from"><Input id="from" type="date" bind:value={from} /></Field>
		<Field label="Sampai" id="to"><Input id="to" type="date" bind:value={to} /></Field>
		<Field label="Status" id="status">
			<Select id="status" bind:value={status}>
				<option value="">Semua</option>
				{#each statuses as s (s)}<option value={s}>{t(`envlab.status.${s}`)}</option>{/each}
			</Select>
		</Field>
		<label class="flex items-center gap-2 pb-2 text-sm">
			<Checkbox bind:checked={unpaid} /> Belum dibayar
		</label>
		{#if session.can('envlab.sample.manage')}
			<Button class="ml-auto" onclick={() => (adding = true)}>Terima sampel</Button>
		{/if}
	</div>
	<DataTable
		columns={['Nomor', 'Pelanggan', 'Sampel', 'Status', 'Biaya', '']}
		{rows}
		empty="Belum ada sampel pada periode ini."
	>
		{#snippet row(s)}
			<Table.Cell class="px-3 py-2">
				<p class="font-medium">{s.number}</p>
				<p class="text-xs text-muted-foreground">{formatDate(s.received_on)}</p>
			</Table.Cell>
			<Table.Cell class="px-3 py-2">{s.customer}</Table.Cell>
			<Table.Cell class="px-3 py-2">
				{s.sample_kind}
				{#if s.location}<p class="text-xs text-muted-foreground">{s.location}</p>{/if}
			</Table.Cell>
			<Table.Cell class="px-3 py-2">
				<Badge tone={statusTones[s.status]}>{t(`envlab.status.${s.status}`)}</Badge>
				{#if late(s)}<Badge tone="danger">Lewat target</Badge>{/if}
				<p class="text-xs text-muted-foreground">{outcome(s)}</p>
			</Table.Cell>
			<Table.Cell class="px-3 py-2 tabular-nums">
				{formatRupiah(s.total)}
				{#if Number(s.total) > 0}
					<p class="text-xs text-muted-foreground">
						{s.paid_on ? `Lunas ${formatDate(s.paid_on)}` : 'Belum dibayar'}
					</p>
				{/if}
			</Table.Cell>
			<Table.Cell class="px-3 py-2 text-right">
				<Button size="sm" variant="outline" onclick={() => open(s.id)}>Buka</Button>
			</Table.Cell>
		{/snippet}
	</DataTable>
</Card>

{#if adding}
	<SampleDialog onclose={() => (adding = false)} saved={(d) => open(d.sample.id)} />
{/if}
