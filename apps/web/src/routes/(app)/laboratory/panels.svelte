<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Panels: tests that are ordered, and may be charged, as one. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
	import {
		Button,
		Card,
		Checkbox,
		DataTable,
		Dialog,
		Field,
		FieldLegend,
		FieldSet,
		Input,
		Select,
		Table
	} from '@rosela/ui';
	import { api } from '#lib/api.js';
	import ActiveBadge from '#lib/components/active-badge.svelte';
	import FormActions from '#lib/components/form-actions.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import { given, toggle } from '#lib/forms.js';
	import { session } from '#lib/session.svelte.js';

	const facility_id = session.facilityId!;
	const path = { facility_id };
	const empty = { code: '', name: '', tariff_id: '', test_ids: [] as string[], is_active: true };
	let panels = $state<Schemas['LabPanel'][]>([]);
	let tests = $state<Schemas['LabTest'][]>([]);
	let tariffs = $state<Schemas['Tariff'][]>([]);
	let panel = $state({ ...empty });
	let editing = $state<string | null>(null);
	let open = $state(false);
	let failure = $state<string | null>(null);
	let busy = $state(false);

	const sections = $derived([...new Set(tests.map((x) => x.section))]);
	const nameOf = (id: string) => tests.find((x) => x.id === id)?.name ?? '-';

	async function load() {
		const query = { all: true };
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/lab/panels', {
			params: { path, query }
		});
		if (data) panels = data.items;
		else failure = errorText(error);
	}
	$effect(() => {
		void load();
		api
			.GET('/api/v1/facilities/{facility_id}/lab/tests', { params: { path } })
			.then(({ data }) => (tests = data?.items ?? []));
		api
			.GET('/api/v1/facilities/{facility_id}/tariffs', { params: { path } })
			.then(({ data }) => (tariffs = data?.items ?? []));
	});

	function start(p?: Schemas['LabPanel']) {
		failure = null;
		editing = p?.id ?? null;
		panel = p
			? {
					code: p.code,
					name: p.name,
					tariff_id: p.tariff_id ?? '',
					test_ids: [...p.test_ids],
					is_active: p.is_active
				}
			: { ...empty };
		open = true;
	}

	function close() {
		open = false;
		failure = null;
	}

	async function save(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const body = { ...panel, tariff_id: given(panel.tariff_id) };
		const { error } = editing
			? await api.PUT('/api/v1/facilities/{facility_id}/lab/panels/{panel_id}', {
					params: { path: { facility_id, panel_id: editing } },
					body
				})
			: await api.POST('/api/v1/facilities/{facility_id}/lab/panels', { params: { path }, body });
		busy = false;
		if (error) failure = errorText(error);
		else {
			close();
			await load();
		}
	}
</script>

<div><Button onclick={() => start()}>Tambah paket</Button></div>
<FormError message={open ? null : failure} />
<Card>
	<DataTable columns={['Kode', 'Paket', 'Pemeriksaan', 'Status', '']} rows={panels}>
		{#snippet row(p)}
			<Table.Cell class="px-3 py-2 font-mono text-xs">{p.code}</Table.Cell>
			<Table.Cell class="px-3 py-2">{p.name}</Table.Cell>
			<Table.Cell class="px-3 py-2 text-muted-foreground">
				{p.test_ids.map(nameOf).join(', ')}
			</Table.Cell>
			<Table.Cell class="px-3 py-2"><ActiveBadge active={p.is_active} /></Table.Cell>
			<Table.Cell class="px-3 py-2 text-right">
				<Button size="sm" variant="ghost" onclick={() => start(p)}>Ubah</Button>
			</Table.Cell>
		{/snippet}
	</DataTable>
</Card>

<Dialog
	{open}
	title={editing ? 'Ubah paket' : 'Tambah paket'}
	description="Dengan tarif, paket ditagih sekali. Tanpa tarif, tiap pemeriksaan ditagih sendiri."
	size="lg"
	error={failure}
	onclose={close}
>
	<form class="grid gap-4" onsubmit={save} novalidate>
		<div class="grid gap-4 sm:grid-cols-3">
			<Field label="Kode" id="p-code">
				<Input id="p-code" bind:value={panel.code} disabled={!!editing} />
			</Field>
			<Field label="Nama" id="p-name">
				<Input id="p-name" bind:value={panel.name} placeholder="Darah lengkap" />
			</Field>
			<Field label="Tarif" id="p-tariff">
				<Select id="p-tariff" bind:value={panel.tariff_id}>
					<option value="">Ikuti tarif pemeriksaan</option>
					{#each tariffs.filter((x) => x.is_active) as x (x.id)}
						<option value={x.id}>{x.name}</option>
					{/each}
				</Select>
			</Field>
		</div>
		{#each sections as section (section)}
			<FieldSet class="grid gap-1 sm:grid-cols-2">
				<FieldLegend class="mb-1 text-xs font-semibold text-muted-foreground">
					{section}
				</FieldLegend>
				{#each tests.filter((x) => x.section === section) as test (test.id)}
					<label class="flex items-center gap-2 text-sm">
						<Checkbox
							checked={panel.test_ids.includes(test.id)}
							onCheckedChange={(c) => (panel.test_ids = toggle(panel.test_ids, test.id, c))}
						/>
						{test.name}
					</label>
				{/each}
			</FieldSet>
		{/each}
		<label class="flex items-center gap-2 text-sm">
			<Checkbox bind:checked={panel.is_active} /> Bisa diminta
		</label>
		<FormActions
			label={editing ? t('action.save') : t('action.add')}
			loading={busy}
			oncancel={close}
		/>
	</form>
</Dialog>
