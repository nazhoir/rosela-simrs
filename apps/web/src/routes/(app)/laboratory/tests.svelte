<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The list of tests the laboratory offers. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
	import { Button, Card, DataTable, Dialog, Field, Input, Select, Table } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import ActiveBadge from '#lib/components/active-badge.svelte';
	import FormActions from '#lib/components/form-actions.svelte';
	import PatientRanges, { fromRange, toRange, type TypedRange } from './patient-ranges.svelte';
	import { given } from '#lib/forms.js';
	import { session } from '#lib/session.svelte.js';

	const facility_id = session.facilityId!;
	let open = $state(false);
	let failure = $state<string | null>(null);
	let busy = $state(false);

	function close() {
		open = false;
		failure = null;
	}

	let tests = $state<Schemas['LabTest'][]>([]);
	let tariffs = $state<Schemas['Tariff'][]>([]);
	const emptyTest = {
		code: '',
		name: '',
		section: '',
		specimen: 'whole_blood' as Schemas['Specimen'],
		value_type: 'numeric' as Schemas['ValueType'],
		unit: '',
		reference_low: '',
		reference_high: '',
		reference_text: '',
		critical_low: '',
		critical_high: '',
		loinc_code: '',
		tariff_id: '',
		position: 0
	};
	let test = $state({ ...emptyTest });
	let ranges = $state<TypedRange[]>([]);
	let testEdit = $state<string | null>(null);
	async function loadTests() {
		const { data } = await api.GET('/api/v1/facilities/{facility_id}/lab/tests', {
			params: { path: { facility_id }, query: { all: true } }
		});
		tests = data?.items ?? [];
	}
	const specimens: Schemas['Specimen'][] = [
		'whole_blood',
		'serum',
		'plasma',
		'urine',
		'stool',
		'sputum',
		'swab',
		'csf',
		'other'
	];
	$effect(() => {
		void loadTests();
		api
			.GET('/api/v1/facilities/{facility_id}/tariffs', { params: { path: { facility_id } } })
			.then(({ data }) => (tariffs = data?.items ?? []));
	});
	function addTest() {
		failure = null;
		testEdit = null;
		test = { ...emptyTest };
		ranges = [];
		open = true;
	}
	async function saveTest(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const current = tests.find((x) => x.id === testEdit);
		const body = {
			...test,
			unit: given(test.unit),
			reference_low: given(test.reference_low),
			reference_high: given(test.reference_high),
			reference_text: given(test.reference_text),
			critical_low: given(test.critical_low),
			critical_high: given(test.critical_high),
			ranges: ranges.map((r) => toRange(r, test.value_type)),
			loinc_code: given(test.loinc_code),
			tariff_id: given(test.tariff_id),
			position: Number(test.position) || 0,
			is_active: current?.is_active ?? true
		};
		const { error } = testEdit
			? await api.PUT('/api/v1/facilities/{facility_id}/lab/tests/{test_id}', {
					params: { path: { facility_id, test_id: testEdit } },
					body
				})
			: await api.POST('/api/v1/facilities/{facility_id}/lab/tests', {
					params: { path: { facility_id } },
					body
				});
		busy = false;
		if (error) failure = errorText(error);
		else {
			close();
			await loadTests();
		}
	}
	function editTest(x: Schemas['LabTest']) {
		failure = null;
		open = true;
		testEdit = x.id;
		ranges = x.ranges.map(fromRange);
		test = {
			code: x.code,
			name: x.name,
			section: x.section,
			specimen: x.specimen,
			value_type: x.value_type,
			unit: x.unit ?? '',
			reference_low: x.reference_low ?? '',
			reference_high: x.reference_high ?? '',
			reference_text: x.reference_text ?? '',
			critical_low: x.critical_low ?? '',
			critical_high: x.critical_high ?? '',
			loinc_code: x.loinc_code ?? '',
			tariff_id: x.tariff_id ?? '',
			position: x.position
		};
	}
</script>

<div><Button onclick={addTest}>Tambah pemeriksaan</Button></div>
<Card>
	<DataTable
		columns={['Kode', 'Pemeriksaan', 'Kelompok', 'Sampel', 'Rujukan', 'Status', '']}
		rows={tests}
	>
		{#snippet row(x)}
			<Table.Cell class="px-3 py-2 font-mono text-xs">{x.code}</Table.Cell>
			<Table.Cell class="px-3 py-2">{x.name}{x.unit ? ` (${x.unit})` : ''}</Table.Cell>
			<Table.Cell class="px-3 py-2">{x.section}</Table.Cell>
			<Table.Cell class="px-3 py-2">{t(`lab.specimen.${x.specimen}`)}</Table.Cell>
			<Table.Cell class="px-3 py-2 text-muted-foreground">
				{x.reference_low ?? ''}{x.reference_low || x.reference_high
					? ' - '
					: ''}{x.reference_high ?? ''}
				{x.reference_text ?? ''}
				{#if x.ranges.length > 0}
					<span class="block text-xs">
						{x.ranges.length} rujukan menurut umur atau jenis kelamin
					</span>
				{/if}
			</Table.Cell>
			<Table.Cell class="px-3 py-2">
				<ActiveBadge active={x.is_active} />
			</Table.Cell>
			<Table.Cell class="px-3 py-2 text-right">
				<Button size="sm" variant="ghost" onclick={() => editTest(x)}>Ubah</Button>
			</Table.Cell>
		{/snippet}
	</DataTable>
</Card>

<Dialog
	{open}
	title={testEdit ? 'Ubah pemeriksaan' : 'Tambah pemeriksaan'}
	description="Nilai rujukan dan batas kritis dipakai untuk menandai hasil. Kode LOINC dipakai saat mengirim ke SATUSEHAT."
	size="lg"
	error={failure}
	onclose={close}
>
	<form class="grid gap-4" onsubmit={saveTest} novalidate>
		<div class="grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
			<Field label="Kode" id="t-code">
				<Input id="t-code" bind:value={test.code} disabled={!!testEdit} />
			</Field>
			<Field label="Nama" id="t-name"><Input id="t-name" bind:value={test.name} /></Field>
			<Field label="Kelompok" id="t-section">
				<Input id="t-section" bind:value={test.section} placeholder="Hematologi" />
			</Field>
			<Field label="Sampel" id="t-specimen">
				<Select id="t-specimen" bind:value={test.specimen}>
					{#each specimens as s (s)}<option value={s}>{t(`lab.specimen.${s}`)}</option>{/each}
				</Select>
			</Field>
			<Field label="Jenis hasil" id="t-type">
				<Select id="t-type" bind:value={test.value_type}>
					<option value="numeric">Angka</option>
					<option value="text">Teks</option>
				</Select>
			</Field>
			<Field label="Satuan" id="t-unit">
				<Input id="t-unit" bind:value={test.unit} placeholder="g/dL" />
			</Field>
			{#if test.value_type === 'numeric'}
				<Field label="Rujukan bawah" id="t-low">
					<Input id="t-low" bind:value={test.reference_low} inputmode="decimal" />
				</Field>
				<Field label="Rujukan atas" id="t-high">
					<Input id="t-high" bind:value={test.reference_high} inputmode="decimal" />
				</Field>
				<Field label="Kritis bawah" id="t-clow">
					<Input id="t-clow" bind:value={test.critical_low} inputmode="decimal" />
				</Field>
				<Field label="Kritis atas" id="t-chigh">
					<Input id="t-chigh" bind:value={test.critical_high} inputmode="decimal" />
				</Field>
			{/if}
			<Field label="Rujukan teks" id="t-text">
				<Input id="t-text" bind:value={test.reference_text} placeholder="Negatif" />
			</Field>
			<Field label="Kode LOINC" id="t-loinc">
				<Input id="t-loinc" bind:value={test.loinc_code} />
			</Field>
			<Field label="Tarif" id="t-tariff">
				<Select id="t-tariff" bind:value={test.tariff_id}>
					<option value="">Tanpa tarif</option>
					{#each tariffs.filter((x) => x.is_active) as x (x.id)}<option value={x.id}>
							{x.name}
						</option>{/each}
				</Select>
			</Field>
		</div>
		<PatientRanges bind:ranges numeric={test.value_type === 'numeric'} />
		<FormActions
			label={testEdit ? t('action.save') : t('action.add')}
			loading={busy}
			oncancel={close}
		/>
	</form>
</Dialog>
