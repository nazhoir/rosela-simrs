<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- What money of the cash book is for, and the account it is booked on. -->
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
		Select,
		Table
	} from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import { session } from '#lib/session.svelte.js';

	const facility_id = session.facilityId!;
	const params = { path: { facility_id } };
	const blank = {
		kind: 'expense' as Schemas['CashKind'],
		code: '',
		name: '',
		account_id: '',
		is_active: true
	};
	let rows = $state<Schemas['CashCategory'][]>([]);
	let accounts = $state<Schemas['Account'][]>([]);
	let editing = $state<string | null>(null);
	let form = $state({ ...blank });
	let open = $state(false);
	let failure = $state<string | null>(null);
	let busy = $state(false);
	const choices = $derived(
		accounts.filter(
			(a) =>
				a.is_active && !a.is_cash && a.kind !== (form.kind === 'income' ? 'expense' : 'revenue')
		)
	);
	const accountName = (id: string) => {
		const a = accounts.find((x) => x.id === id);
		return a ? `${a.code} ${a.name}` : '';
	};

	async function load() {
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/cash-categories', {
			params
		});
		rows = data?.items ?? [];
		failure = data ? null : errorText(error);
	}
	$effect(() => {
		void load();
		api
			.GET('/api/v1/facilities/{facility_id}/finance/accounts', { params })
			.then(({ data }) => (accounts = data?.items ?? []));
	});

	function edit(c?: Schemas['CashCategory']) {
		editing = c?.id ?? null;
		form = c
			? {
					kind: c.kind,
					code: c.code,
					name: c.name,
					account_id: c.account_id,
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
			? await api.PUT('/api/v1/facilities/{facility_id}/cash-categories/{category_id}', {
					params: { path: { facility_id, category_id: editing } },
					body: form
				})
			: await api.POST('/api/v1/facilities/{facility_id}/cash-categories', { params, body: form });
		busy = false;
		failure = error ? errorText(error) : null;
		if (error) return;
		open = false;
		await load();
	}
</script>

{#if !open}<FormError message={failure} />{/if}
<div><Button onclick={() => edit()}>Tambah kategori</Button></div>
<Card>
	<DataTable
		columns={['Kode', 'Nama', 'Jenis', 'Akun', '']}
		{rows}
		empty="Belum ada kategori. Tambahkan misalnya listrik, bensin atau sewa kantin."
	>
		{#snippet row(c)}
			<Table.Cell class="px-3 py-2 font-mono text-xs">{c.code}</Table.Cell>
			<Table.Cell class="px-3 py-2">
				<span class="font-semibold">{c.name}</span>
				{#if !c.is_active}<Badge>Tidak aktif</Badge>{/if}
			</Table.Cell>
			<Table.Cell class="px-3 py-2">{t(`cash.kind.${c.kind}`)}</Table.Cell>
			<Table.Cell class="px-3 py-2">{accountName(c.account_id)}</Table.Cell>
			<Table.Cell class="px-3 py-2 text-right">
				<Button size="sm" variant="outline" onclick={() => edit(c)}>{t('action.edit')}</Button>
			</Table.Cell>
		{/snippet}
	</DataTable>
</Card>

<Dialog bind:open title={editing ? 'Ubah kategori' : 'Tambah kategori'} error={failure}>
	<form class="grid gap-4" onsubmit={save}>
		<div class="grid gap-4 sm:grid-cols-2">
			<Field label="Jenis" id="category-kind">
				<Select id="category-kind" bind:value={form.kind} disabled={!!editing}>
					{#each ['expense', 'income'] as k (k)}
						<option value={k}>{t(`cash.kind.${k}`)}</option>
					{/each}
				</Select>
			</Field>
			<Field label="Akun" id="category-account">
				<Select id="category-account" bind:value={form.account_id} required>
					<option value="">
						{accounts.length ? 'Pilih akun' : 'Isi bagan akun dulu di Keuangan'}
					</option>
					{#each choices as a (a.id)}<option value={a.id}>{a.code} {a.name}</option>{/each}
				</Select>
			</Field>
			<Field label="Kode" id="category-code">
				<Input id="category-code" bind:value={form.code} required />
			</Field>
			<Field label="Nama" id="category-name">
				<Input id="category-name" bind:value={form.name} required />
			</Field>
		</div>
		<label class="flex items-center gap-2 text-sm">
			<Checkbox bind:checked={form.is_active} />
			Masih dipakai
		</label>
		<FormActions loading={busy} oncancel={() => (open = false)} />
	</form>
</Dialog>
