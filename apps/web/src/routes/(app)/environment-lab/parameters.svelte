<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- What the laboratory can test, how, and for how much. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatRupiah } from '@rosela/i18n';
	import {
		Badge,
		Button,
		Card,
		Checkbox,
		DataTable,
		Dialog,
		Field,
		Input,
		Select,
		Table
	} from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import { given } from '#lib/forms.js';
	import { session } from '#lib/session.svelte.js';
	import { categoryText } from './envlab.js';

	const facility_id = session.facilityId!;
	const categories = ['physics', 'chemistry', 'microbiology'] as const;
	let rows = $state<Schemas['EnvParameter'][]>([]);
	let editing = $state<string | null>(null);
	let form = $state({
		name: '',
		category: 'chemistry' as Schemas['EnvCategory'],
		method: '',
		unit: '',
		price: '0',
		is_active: true
	});
	let open = $state(false);
	let failure = $state<string | null>(null);
	let busy = $state(false);

	async function load() {
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/env-lab/parameters', {
			params: { path: { facility_id } }
		});
		rows = data?.items ?? [];
		failure = data ? null : errorText(error);
	}
	$effect(() => {
		void load();
	});

	function edit(r: Schemas['EnvParameter'] | null) {
		editing = r?.id ?? null;
		form = {
			name: r?.name ?? '',
			category: r?.category ?? form.category,
			method: r?.method ?? '',
			unit: r?.unit ?? '',
			price: r?.price ?? '0',
			is_active: r?.is_active ?? true
		};
		failure = null;
		open = true;
	}

	async function save(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const body = {
			name: form.name,
			category: form.category,
			method: given(form.method),
			unit: given(form.unit),
			price: String(form.price || 0),
			is_active: form.is_active
		};
		const { error } = editing
			? await api.PUT('/api/v1/facilities/{facility_id}/env-lab/parameters/{parameter_id}', {
					params: { path: { facility_id, parameter_id: editing } },
					body
				})
			: await api.POST('/api/v1/facilities/{facility_id}/env-lab/parameters', {
					params: { path: { facility_id } },
					body
				});
		busy = false;
		failure = error ? errorText(error) : null;
		if (failure) return;
		open = false;
		await load();
	}
</script>

{#if !open}<FormError message={failure} />{/if}
<Card>
	<div class="mb-3 flex justify-end">
		<Button onclick={() => edit(null)}>Tambah parameter</Button>
	</div>
	<DataTable
		columns={['Parameter', 'Kategori', 'Metode', 'Satuan', 'Harga', '']}
		{rows}
		empty="Belum ada parameter uji."
	>
		{#snippet row(r)}
			<Table.Cell class="px-3 py-2 font-medium">
				{r.name}
				{#if !r.is_active}<Badge>Tidak dipakai</Badge>{/if}
			</Table.Cell>
			<Table.Cell class="px-3 py-2">{categoryText(r.category)}</Table.Cell>
			<Table.Cell class="px-3 py-2">{r.method ?? '-'}</Table.Cell>
			<Table.Cell class="px-3 py-2">{r.unit ?? '-'}</Table.Cell>
			<Table.Cell class="px-3 py-2 tabular-nums">{formatRupiah(r.price)}</Table.Cell>
			<Table.Cell class="px-3 py-2 text-right">
				<Button size="sm" variant="ghost" onclick={() => edit(r)}>Ubah</Button>
			</Table.Cell>
		{/snippet}
	</DataTable>
</Card>

<Dialog bind:open title={editing ? 'Ubah parameter' : 'Tambah parameter'} error={failure}>
	<form class="grid gap-4 sm:grid-cols-2" onsubmit={save}>
		<Field label="Nama parameter" id="name">
			<Input id="name" required maxlength={120} bind:value={form.name} />
		</Field>
		<Field label="Kategori" id="category">
			<Select id="category" bind:value={form.category}>
				{#each categories as c (c)}<option value={c}>{categoryText(c)}</option>{/each}
			</Select>
		</Field>
		<Field label="Metode (opsional)" id="method">
			<Input id="method" maxlength={120} bind:value={form.method} />
		</Field>
		<Field label="Satuan (opsional)" id="unit">
			<Input id="unit" maxlength={40} bind:value={form.unit} />
		</Field>
		<Field label="Harga" id="price">
			<Input id="price" type="number" min={0} step="0.01" bind:value={form.price} />
		</Field>
		<label class="flex items-center gap-2 self-end pb-2 text-sm">
			<Checkbox bind:checked={form.is_active} /> Dipakai
		</label>
		<div class="sm:col-span-2">
			<FormActions label="Simpan" loading={busy} oncancel={() => (open = false)} />
		</div>
	</form>
</Dialog>
