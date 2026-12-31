<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Banks, landlords and others the facility owes besides its suppliers. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
	import {
		Badge,
		Button,
		Card,
		Checkbox,
		DataTable,
		Dialog,
		Field,
		Input,
		Table,
		Textarea
	} from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import { session } from '#lib/session.svelte.js';

	const facility_id = session.facilityId!;
	const params = { path: { facility_id } };
	const canManage = session.can('finance.payable.manage');
	const blank = { code: '', name: '', phone: '', address: '', is_active: true };
	let rows = $state<Schemas['Creditor'][]>([]);
	let editing = $state<string | null>(null);
	let form = $state({ ...blank });
	let open = $state(false);
	let failure = $state<string | null>(null);
	let busy = $state(false);

	async function load() {
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/creditors', { params });
		rows = data?.items ?? [];
		failure = data ? null : errorText(error);
	}
	$effect(() => {
		void load();
	});

	function edit(c?: Schemas['Creditor']) {
		editing = c?.id ?? null;
		form = c
			? {
					code: c.code,
					name: c.name,
					phone: c.phone ?? '',
					address: c.address ?? '',
					is_active: c.is_active
				}
			: { ...blank };
		failure = null;
		open = true;
	}

	async function save(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const { error } = editing
			? await api.PUT('/api/v1/facilities/{facility_id}/creditors/{creditor_id}', {
					params: { path: { facility_id, creditor_id: editing } },
					body: form
				})
			: await api.POST('/api/v1/facilities/{facility_id}/creditors', { params, body: form });
		busy = false;
		failure = error ? errorText(error) : null;
		if (error) return;
		open = false;
		await load();
	}
</script>

{#if !open}<FormError message={failure} />{/if}
{#if canManage}
	<div><Button onclick={() => edit()}>Tambah pemberi utang</Button></div>
{/if}
<Card description="Pemasok barang diatur di halaman stok farmasi dan dipakai semua logistik.">
	<DataTable
		columns={['Kode', 'Nama', 'Telepon', '']}
		{rows}
		empty="Belum ada pemberi utang selain pemasok."
	>
		{#snippet row(c)}
			<Table.Cell class="px-3 py-2 font-mono text-xs">{c.code}</Table.Cell>
			<Table.Cell class="px-3 py-2">
				<span class="font-semibold">{c.name}</span>
				{#if !c.is_active}<Badge>Tidak aktif</Badge>{/if}
			</Table.Cell>
			<Table.Cell class="px-3 py-2">{c.phone ?? '-'}</Table.Cell>
			<Table.Cell class="px-3 py-2 text-right">
				{#if canManage}
					<Button size="sm" variant="outline" onclick={() => edit(c)}>{t('action.edit')}</Button>
				{/if}
			</Table.Cell>
		{/snippet}
	</DataTable>
</Card>

<Dialog bind:open title={editing ? 'Ubah pemberi utang' : 'Tambah pemberi utang'} error={failure}>
	<form class="grid gap-4" onsubmit={save}>
		<div class="grid gap-4 sm:grid-cols-2">
			<Field label="Kode" id="creditor-code">
				<Input id="creditor-code" bind:value={form.code} required />
			</Field>
			<Field label="Nama" id="creditor-name">
				<Input id="creditor-name" bind:value={form.name} required />
			</Field>
			<Field label="Telepon (opsional)" id="creditor-phone">
				<Input id="creditor-phone" bind:value={form.phone} />
			</Field>
		</div>
		<Field label="Alamat (opsional)" id="creditor-address">
			<Textarea id="creditor-address" rows={2} bind:value={form.address} />
		</Field>
		<label class="flex items-center gap-2 text-sm">
			<Checkbox bind:checked={form.is_active} />
			Masih dipakai
		</label>
		<FormActions loading={busy} oncancel={() => (open = false)} />
	</form>
</Dialog>
