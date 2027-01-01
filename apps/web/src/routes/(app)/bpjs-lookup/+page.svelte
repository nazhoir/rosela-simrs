<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Questions to BPJS: references, referrals, claims, the back-referral
     programme and the online queue. The answer is a table with the names
     BPJS uses; nothing is kept here. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
	import { Button, Card, DataTable, Field, Input, Select, Table } from '@rosela/ui';
	import { onMount } from 'svelte';
	import { api } from '#lib/api.js';
	import FormError from '#lib/components/form-error.svelte';
	import ViewSwitch from '#lib/components/view-switch.svelte';
	import { today } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';

	const facility_id = session.facilityId!;
	const groups: Schemas['LookupGroup'][] = [
		'references',
		'referrals',
		'claims',
		'prb',
		'queue',
		'primary',
		'primary_references',
		'pharmacy'
	];
	let all = $state<Schemas['BpjsLookupInfo'][]>([]);
	let group = $state<Schemas['LookupGroup']>('references');
	let lookup = $state<Schemas['BpjsLookup']>('diagnoses');
	let answer = $state<Schemas['BpjsTable'] | null>(null);
	let failure = $state<string | null>(null);
	let busy = $state(false);
	let form = $state<Record<Schemas['LookupParam'], string>>({
		keyword: '',
		number: '',
		card: '',
		date: today(),
		from: today().slice(0, 8) + '01',
		to: today(),
		month: String(Number(today().slice(5, 7))),
		year: today().slice(0, 4),
		service: '2',
		claim_status: '1',
		level: '1',
		polyclinic: '',
		area: '',
		care: '10',
		inpatient: 'false',
		allergy: '01',
		specialty: '',
		subspecialty: '',
		facility_type: '',
		special: '',
		club: '01',
		drug_kind: '2',
		drug_claim_status: '1'
	});
	const choices: Partial<Record<Schemas['LookupParam'], string[]>> = {
		service: ['1', '2'],
		claim_status: ['1', '2', '3'],
		level: ['1', '2'],
		care: ['10', '20', '50'],
		inpatient: ['false', 'true'],
		allergy: ['01', '02', '03'],
		club: ['01', '02'],
		drug_kind: ['0', '1', '2', '3'],
		drug_claim_status: ['0', '1']
	};
	const inGroup = $derived(all.filter((x) => x.group === group));
	const params = $derived(all.find((x) => x.lookup === lookup)?.params ?? []);

	onMount(async () => {
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/bpjs/lookups', {
			params: { path: { facility_id } }
		});
		if (data) all = data.items;
		else failure = errorText(error);
	});

	$effect(() => {
		lookup = inGroup[0]?.lookup ?? 'diagnoses';
		answer = null;
		failure = null;
	});

	async function ask(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const query = Object.fromEntries(params.map((p) => [p, form[p].trim()]));
		const { data, error } = await api.GET(
			'/api/v1/facilities/{facility_id}/bpjs/lookups/{lookup}',
			{ params: { path: { facility_id, lookup }, query } }
		);
		busy = false;
		answer = data ?? null;
		failure = error ? errorText(error) : null;
	}
</script>

<div>
	<h1 class="text-2xl font-extrabold">Cari di BPJS</h1>
	<p class="text-sm text-muted-foreground">
		Referensi, rujukan, klaim, program rujuk balik dan antrean langsung dari BPJS. Jawabannya tidak
		disimpan di sini.
	</p>
</div>

<ViewSwitch
	bind:value={group}
	views={groups.map((g) => [g, t(`bpjs.lookup_group.${g}`)] as const)}
	label="Kelompok"
/>

<Card contentClass="grid gap-4">
	<form class="flex flex-wrap items-end gap-3" onsubmit={ask}>
		<Field label="Yang dicari" id="lookup">
			<Select id="lookup" bind:value={lookup} onchange={() => (answer = null)}>
				{#each inGroup as x (x.lookup)}
					<option value={x.lookup}>{t(`bpjs.lookup.${x.lookup}`)}</option>
				{/each}
			</Select>
		</Field>
		{#each params as p (p)}
			<Field label={t(`bpjs.lookup_param.${p}`)} id="param-{p}">
				{#if choices[p]}
					<Select id="param-{p}" bind:value={form[p]}>
						{#each choices[p] ?? [] as c (c)}
							<option value={c}>{t(`bpjs.lookup_choice.${p}.${c}`)}</option>
						{/each}
					</Select>
				{:else}
					<Input
						id="param-{p}"
						type={p === 'date' || p === 'from' || p === 'to' ? 'date' : 'text'}
						inputmode={p === 'card' || p === 'month' || p === 'year' ? 'numeric' : undefined}
						bind:value={form[p]}
					/>
				{/if}
			</Field>
		{/each}
		<Button type="submit" loading={busy}>Cari</Button>
	</form>
	<FormError message={failure} />
	{#if answer}
		<div class="overflow-x-auto">
			<DataTable columns={answer.columns} rows={answer.rows} empty="BPJS tidak punya datanya.">
				{#snippet row(cells)}
					{#each cells as c, n (n)}
						<Table.Cell class="px-3 py-2">{c || '-'}</Table.Cell>
					{/each}
				{/snippet}
			</DataTable>
		</div>
	{/if}
</Card>
