<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- People who buy at a price of their own. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText } from '@rosela/i18n';
	import {
		Badge,
		Button,
		Card,
		Checkbox,
		DataTable,
		Dialog,
		Field,
		Input,
		Table
	} from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import { given } from '#lib/forms.js';
	import { session } from '#lib/session.svelte.js';

	const facility_id = session.facilityId!;
	const canManage = session.can('shop.price.manage');
	const blank = { code: '', name: '', phone: '', address: '', discount: '0', is_active: true };
	let items = $state<Schemas['ShopMember'][]>([]);
	let failure = $state<string | null>(null);
	/** The member being changed, or 'new'. */
	let editing = $state<string | null>(null);
	let form = $state({ ...blank });
	let dialogFailure = $state<string | null>(null);
	let busy = $state(false);

	async function load() {
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/shop/members', {
			params: { path: { facility_id } }
		});
		failure = error ? errorText(error) : null;
		if (data) items = data.items;
	}
	$effect(() => void load());

	function edit(m: Schemas['ShopMember'] | null) {
		editing = m?.id ?? 'new';
		dialogFailure = null;
		form = m
			? {
					code: m.code,
					name: m.name,
					phone: m.phone ?? '',
					address: m.address ?? '',
					discount: String(Number(m.discount_percent)).replace('.', ','),
					is_active: m.is_active
				}
			: { ...blank };
	}

	async function save(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const body = {
			code: form.code,
			name: form.name,
			phone: given(form.phone),
			address: given(form.address),
			discount_percent: form.discount.trim().replace(',', '.') || '0',
			is_active: form.is_active
		};
		const { data, error } =
			editing === 'new'
				? await api.POST('/api/v1/facilities/{facility_id}/shop/members', {
						params: { path: { facility_id } },
						body
					})
				: await api.PUT('/api/v1/facilities/{facility_id}/shop/members/{member_id}', {
						params: { path: { facility_id, member_id: editing! } },
						body
					});
		busy = false;
		if (!data) {
			dialogFailure = errorText(error);
			return;
		}
		editing = null;
		await load();
	}
</script>

<FormError message={failure} />
<Card>
	{#if canManage}
		<div class="mb-3 flex justify-end">
			<Button onclick={() => edit(null)}>Tambah anggota</Button>
		</div>
	{/if}
	<DataTable
		columns={['Kode', 'Nama', 'Telepon', 'Potongan', '']}
		rows={items}
		empty="Belum ada anggota."
	>
		{#snippet row(m)}
			<Table.Cell class="px-3 py-2 font-mono text-xs">{m.code}</Table.Cell>
			<Table.Cell class="px-3 py-2">
				{m.name}
				{#if !m.is_active}<Badge>Tidak aktif</Badge>{/if}
			</Table.Cell>
			<Table.Cell class="px-3 py-2">{m.phone ?? '-'}</Table.Cell>
			<Table.Cell class="px-3 py-2 tabular-nums">{Number(m.discount_percent)}%</Table.Cell>
			<Table.Cell class="px-3 py-2 text-right">
				{#if canManage}
					<Button size="sm" variant="ghost" onclick={() => edit(m)}>Ubah</Button>
				{/if}
			</Table.Cell>
		{/snippet}
	</DataTable>
</Card>

<Dialog
	open={editing !== null}
	title={editing === 'new' ? 'Anggota baru' : 'Ubah anggota'}
	error={dialogFailure}
	onclose={() => (editing = null)}
>
	<form class="grid gap-4" onsubmit={save}>
		<div class="grid gap-4 sm:grid-cols-2">
			<Field label="Kode" id="member-code">
				<Input id="member-code" bind:value={form.code} required autocomplete="off" />
			</Field>
			<Field label="Potongan (%)" id="member-discount">
				<Input id="member-discount" bind:value={form.discount} inputmode="decimal" />
			</Field>
			<Field label="Nama" id="member-name">
				<Input id="member-name" bind:value={form.name} required autocomplete="off" />
			</Field>
			<Field label="Telepon" id="member-phone">
				<Input id="member-phone" bind:value={form.phone} autocomplete="off" />
			</Field>
		</div>
		<Field label="Alamat" id="member-address">
			<Input id="member-address" bind:value={form.address} autocomplete="off" />
		</Field>
		<label class="flex items-center gap-2 text-sm">
			<Checkbox bind:checked={form.is_active} /> Aktif
		</label>
		<FormActions label="Simpan anggota" loading={busy} oncancel={() => (editing = null)} />
	</form>
</Dialog>
