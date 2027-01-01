<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Blood components: how long each keeps and what a bag costs. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatRupiah, t } from '@rosela/i18n';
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
	import { session } from '#lib/session.svelte.js';

	const facility_id = session.facilityId!;
	const kinds = ['whole', 'red_cells', 'plasma', 'platelets'] as const;
	const blank = {
		code: '',
		name: '',
		kind: 'red_cells' as Schemas['ComponentKind'],
		shelf_days: 35,
		price: '0',
		is_active: true
	};
	let rows = $state<Schemas['BloodComponent'][]>([]);
	let editing = $state<string | null>(null);
	let form = $state({ ...blank });
	let open = $state(false);
	let failure = $state<string | null>(null);
	let busy = $state(false);

	async function load() {
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/blood/components', {
			params: { path: { facility_id } }
		});
		rows = data?.items ?? [];
		failure = data ? null : errorText(error);
	}
	$effect(() => {
		void load();
	});

	function edit(c: Schemas['BloodComponent'] | null) {
		editing = c?.id ?? null;
		form = c ? { ...blank, ...c } : { ...blank };
		failure = null;
		open = true;
	}

	async function save(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const body = {
			code: form.code,
			name: form.name,
			kind: form.kind,
			shelf_days: Number(form.shelf_days),
			price: String(form.price || 0),
			is_active: form.is_active
		};
		const { error } = editing
			? await api.PUT('/api/v1/facilities/{facility_id}/blood/components/{component_id}', {
					params: { path: { facility_id, component_id: editing } },
					body
				})
			: await api.POST('/api/v1/facilities/{facility_id}/blood/components', {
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
		<Button onclick={() => edit(null)}>Tambah komponen</Button>
	</div>
	<DataTable
		columns={['Kode', 'Nama', 'Jenis', 'Masa simpan', 'Harga per kantong', '']}
		{rows}
		empty="Belum ada komponen. Tambahkan dulu, misalnya WB, PRC, FFP dan TC."
	>
		{#snippet row(c)}
			<Table.Cell class="px-3 py-2">{c.code}</Table.Cell>
			<Table.Cell class="px-3 py-2 font-medium">
				{c.name}
				{#if !c.is_active}<Badge>Tidak dipakai</Badge>{/if}
			</Table.Cell>
			<Table.Cell class="px-3 py-2">{t(`blood.kind.${c.kind}`)}</Table.Cell>
			<Table.Cell class="px-3 py-2 tabular-nums">{c.shelf_days} hari</Table.Cell>
			<Table.Cell class="px-3 py-2 tabular-nums">{formatRupiah(c.price)}</Table.Cell>
			<Table.Cell class="px-3 py-2 text-right">
				<Button size="sm" variant="ghost" onclick={() => edit(c)}>Ubah</Button>
			</Table.Cell>
		{/snippet}
	</DataTable>
</Card>

<Dialog bind:open title={editing ? 'Ubah komponen' : 'Tambah komponen'} error={failure}>
	<form class="grid gap-4 sm:grid-cols-2" onsubmit={save}>
		<Field label="Kode" id="code">
			<Input id="code" required maxlength={20} bind:value={form.code} />
		</Field>
		<Field label="Nama" id="name">
			<Input id="name" required maxlength={100} bind:value={form.name} />
		</Field>
		<Field label="Jenis" id="kind" hint="Menentukan golongan darah yang cocok.">
			<Select id="kind" bind:value={form.kind}>
				{#each kinds as k (k)}<option value={k}>{t(`blood.kind.${k}`)}</option>{/each}
			</Select>
		</Field>
		<Field label="Masa simpan (hari)" id="shelf_days">
			<Input id="shelf_days" type="number" min={1} max={1100} bind:value={form.shelf_days} />
		</Field>
		<Field label="Harga per kantong" id="price">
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
