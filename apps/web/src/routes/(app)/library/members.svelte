<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Who may borrow. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatRupiah, t } from '@rosela/i18n';
	import { Badge, Button, Card, DataTable, Dialog, Field, Input, Select, Table } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import { given } from '#lib/forms.js';
	import { formatDate, today } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';

	type Row = Schemas['LibraryMember'];
	const facility_id = session.facilityId!;
	const blank = () => ({
		code: '',
		kind: 'employee' as Schemas['LibraryMemberKind'],
		name: '',
		identity_no: '',
		phone: '',
		email: '',
		address: '',
		joined_on: today(),
		valid_until: ''
	});
	let q = $state('');
	let rows = $state<Row[]>([]);
	/** The member being changed, or 'new'. */
	let editing = $state<string | null>(null);
	let form = $state(blank());
	let failure = $state<string | null>(null);
	let dialogFailure = $state<string | null>(null);
	let busy = $state(false);

	async function load() {
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/library/members', {
			params: { path: { facility_id }, query: { q: given(q) } }
		});
		failure = error ? errorText(error) : null;
		if (data) rows = data.items;
	}
	$effect(() => {
		void q;
		const timer = setTimeout(load, 250);
		return () => clearTimeout(timer);
	});

	function edit(m: Row | null) {
		editing = m?.id ?? 'new';
		dialogFailure = null;
		form = m
			? {
					code: m.code,
					kind: m.kind,
					name: m.name,
					identity_no: m.identity_no ?? '',
					phone: m.phone ?? '',
					email: m.email ?? '',
					address: m.address ?? '',
					joined_on: m.joined_on,
					valid_until: m.valid_until ?? ''
				}
			: blank();
	}

	async function save(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const body = {
			code: form.code,
			kind: form.kind,
			name: form.name,
			identity_no: given(form.identity_no),
			phone: given(form.phone),
			email: given(form.email),
			address: given(form.address),
			joined_on: form.joined_on,
			valid_until: form.valid_until || undefined
		};
		const { data, error } =
			editing === 'new'
				? await api.POST('/api/v1/facilities/{facility_id}/library/members', {
						params: { path: { facility_id } },
						body
					})
				: await api.PUT('/api/v1/facilities/{facility_id}/library/members/{member_id}', {
						params: { path: { facility_id, member_id: editing! } },
						body
					});
		busy = false;
		dialogFailure = data ? null : errorText(error);
		if (!data) return;
		editing = null;
		await load();
	}
</script>

<FormError message={failure} />
<Card>
	<div class="mb-3 flex flex-wrap items-end gap-3">
		<div class="min-w-56 flex-1">
			<Field label="Cari nama atau nomor" id="member-q">
				<Input id="member-q" bind:value={q} />
			</Field>
		</div>
		<Button onclick={() => edit(null)}>Tambah anggota</Button>
	</div>
	<DataTable
		columns={['Nomor', 'Nama', 'Berlaku sampai', 'Dipinjam', 'Denda', '']}
		{rows}
		empty="Belum ada anggota."
	>
		{#snippet row(m)}
			<Table.Cell class="px-3 py-2 font-mono text-xs">{m.code}</Table.Cell>
			<Table.Cell class="px-3 py-2">
				{m.name}
				<span class="block text-xs text-muted-foreground">
					{t(`library.member.${m.kind}`)}{m.identity_no ? `, ${m.identity_no}` : ''}
				</span>
			</Table.Cell>
			<Table.Cell class="px-3 py-2">
				{#if m.valid_until && m.valid_until < today()}
					<Badge tone="danger">Habis {formatDate(m.valid_until)}</Badge>
				{:else}
					{m.valid_until ? formatDate(m.valid_until) : 'Tanpa batas'}
				{/if}
			</Table.Cell>
			<Table.Cell class="px-3 py-2 tabular-nums">{m.loans}</Table.Cell>
			<Table.Cell class="px-3 py-2 tabular-nums">
				{Number(m.fines_due) > 0 ? formatRupiah(m.fines_due) : '-'}
			</Table.Cell>
			<Table.Cell class="px-3 py-2 text-right">
				<Button size="sm" variant="ghost" onclick={() => edit(m)}>Ubah</Button>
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
			<Field label="Nomor anggota" id="member-code">
				<Input id="member-code" bind:value={form.code} required autocomplete="off" />
			</Field>
			<Field label="Jenis" id="member-kind">
				<Select id="member-kind" bind:value={form.kind}>
					{#each ['employee', 'patient', 'public'] as const as k (k)}
						<option value={k}>{t(`library.member.${k}`)}</option>
					{/each}
				</Select>
			</Field>
			<Field label="Nama" id="member-name">
				<Input id="member-name" bind:value={form.name} required autocomplete="off" />
			</Field>
			<Field label="NIP, nomor RM atau nomor lain" id="member-identity">
				<Input id="member-identity" bind:value={form.identity_no} autocomplete="off" />
			</Field>
			<Field label="Telepon" id="member-phone">
				<Input id="member-phone" bind:value={form.phone} autocomplete="off" />
			</Field>
			<Field label="Email" id="member-email">
				<Input id="member-email" type="email" bind:value={form.email} autocomplete="off" />
			</Field>
			<Field label="Bergabung" id="member-joined">
				<Input id="member-joined" type="date" bind:value={form.joined_on} required />
			</Field>
			<Field label="Berlaku sampai" id="member-until" hint="Kosongkan bila tanpa batas.">
				<Input id="member-until" type="date" bind:value={form.valid_until} />
			</Field>
		</div>
		<Field label="Alamat" id="member-address">
			<Input id="member-address" bind:value={form.address} autocomplete="off" />
		</Field>
		<FormActions label="Simpan anggota" loading={busy} oncancel={() => (editing = null)} />
	</form>
</Dialog>
