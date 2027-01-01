<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The papers the facility keeps of its employees, and which of them
     everyone should have. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText } from '@rosela/i18n';
	import { Button, Card, Checkbox, DataTable, Dialog, Field, Input, Table } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import ActiveBadge from '#lib/components/active-badge.svelte';
	import FormActions from '#lib/components/form-actions.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import { session } from '#lib/session.svelte.js';

	const facility_id = session.facilityId!;
	const canManage = session.can('hr.personnel.manage');
	let rows = $state<Schemas['DocumentKind'][]>([]);
	let editing = $state<{
		id: string | null;
		name: string;
		is_required: boolean;
		is_active: boolean;
	} | null>(null);
	let failure = $state<string | null>(null);
	let busy = $state(false);

	async function load() {
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/hr/document-kinds', {
			params: { path: { facility_id } }
		});
		rows = data?.items ?? [];
		failure = data ? null : errorText(error);
	}
	$effect(() => {
		void load();
	});

	async function save(e: SubmitEvent) {
		e.preventDefault();
		if (!editing) return;
		busy = true;
		const { id, ...body } = editing;
		const { error } = id
			? await api.PUT('/api/v1/facilities/{facility_id}/hr/document-kinds/{kind_id}', {
					params: { path: { facility_id, kind_id: id } },
					body
				})
			: await api.POST('/api/v1/facilities/{facility_id}/hr/document-kinds', {
					params: { path: { facility_id } },
					body
				});
		busy = false;
		failure = error ? errorText(error) : null;
		if (error) return;
		editing = null;
		await load();
	}
</script>

{#if !editing}<FormError message={failure} />{/if}
<Card>
	{#if canManage}
		<div class="mb-3 flex justify-end">
			<Button
				size="sm"
				onclick={() => (editing = { id: null, name: '', is_required: true, is_active: true })}
			>
				Tambah jenis berkas
			</Button>
		</div>
	{/if}
	<DataTable
		columns={['Jenis berkas', 'Wajib', 'Status', '']}
		{rows}
		empty="Belum ada jenis berkas, misalnya Ijazah, STR, SIP atau KTP."
	>
		{#snippet row(r)}
			<Table.Cell class="px-3 py-2 font-medium">{r.name}</Table.Cell>
			<Table.Cell class="px-3 py-2">{r.is_required ? 'Ya' : 'Tidak'}</Table.Cell>
			<Table.Cell class="px-3 py-2"><ActiveBadge active={r.is_active} /></Table.Cell>
			<Table.Cell class="px-3 py-2 text-right">
				{#if canManage}
					<Button size="sm" variant="outline" onclick={() => (editing = { ...r })}>Ubah</Button>
				{/if}
			</Table.Cell>
		{/snippet}
	</DataTable>
</Card>

<Dialog
	open={editing !== null}
	title={editing?.id ? 'Ubah jenis berkas' : 'Tambah jenis berkas'}
	error={failure}
	size="sm"
	onclose={() => (editing = null)}
>
	{#if editing}
		<form class="grid gap-4" onsubmit={save}>
			<Field label="Nama" id="kind-name">
				<Input id="kind-name" maxlength={100} bind:value={editing.name} required />
			</Field>
			<label class="flex items-center gap-2 text-sm">
				<Checkbox bind:checked={editing.is_required} /> Wajib ada untuk semua pegawai
			</label>
			<label class="flex items-center gap-2 text-sm">
				<Checkbox bind:checked={editing.is_active} /> Masih dipakai
			</label>
			<FormActions loading={busy} oncancel={() => (editing = null)} />
		</form>
	{/if}
</Dialog>
