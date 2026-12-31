<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The bank account each supplier and creditor is paid on. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatDateTime, t } from '@rosela/i18n';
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

	type Row = Schemas['PayeeAccount'];
	const params = { path: { facility_id: session.facilityId! } };
	const canManage = session.can('finance.payable.manage');
	const blank = {
		payee: '',
		bank_code: '',
		bank_name: '',
		account_no: '',
		same_bank: false,
		holder_name: '',
		holder_kind: 'business' as Schemas['AccountHolderKind']
	};
	let rows = $state<Row[]>([]);
	let payees = $state<{ value: string; name: string }[]>([]);
	let form = $state({ ...blank });
	let editing = $state(false);
	let open = $state(false);
	let failure = $state<string | null>(null);
	let busy = $state('');

	async function load() {
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/payee-accounts', {
			params
		});
		rows = data?.items ?? [];
		failure = data ? null : errorText(error);
	}
	$effect(() => {
		void load();
	});

	async function start(r?: Row) {
		editing = !!r;
		form = r
			? {
					payee: r.supplier_id ? `s:${r.supplier_id}` : `c:${r.creditor_id}`,
					bank_code: r.bank_code,
					bank_name: r.bank_name,
					account_no: r.account_no,
					same_bank: r.same_bank,
					holder_name: r.holder_name,
					holder_kind: r.holder_kind
				}
			: { ...blank };
		failure = null;
		open = true;
		const [s, c] = await Promise.all([
			api.GET('/api/v1/facilities/{facility_id}/pharmacy/suppliers', { params }),
			api.GET('/api/v1/facilities/{facility_id}/creditors', { params })
		]);
		payees = [
			...(s.data?.items ?? []).map((x) => ({ value: `s:${x.id}`, name: x.name })),
			...(c.data?.items ?? []).map((x) => ({ value: `c:${x.id}`, name: x.name }))
		].sort((a, b) => a.name.localeCompare(b.name));
	}

	async function save(e: SubmitEvent) {
		e.preventDefault();
		busy = 'save';
		const { payee, ...rest } = form;
		const id = payee.slice(2);
		const { error } = await api.PUT('/api/v1/facilities/{facility_id}/payee-accounts', {
			params,
			body: { ...rest, ...(payee.startsWith('s:') ? { supplier_id: id } : { creditor_id: id }) }
		});
		busy = '';
		failure = error ? errorText(error) : null;
		if (error) return;
		open = false;
		await load();
	}

	async function check(r: Row) {
		busy = r.id;
		const { data, error } = await api.POST(
			'/api/v1/facilities/{facility_id}/payee-accounts/{account_id}/check',
			{ params: { path: { ...params.path, account_id: r.id } } }
		);
		busy = '';
		failure = data ? null : errorText(error);
		if (data) rows = rows.map((x) => (x.id === data.id ? data : x));
	}
	const same = (a: string, b: string) =>
		a.replace(/[^a-z0-9]/gi, '').toLowerCase() === b.replace(/[^a-z0-9]/gi, '').toLowerCase();
</script>

{#if !open}<FormError message={failure} />{/if}
{#if canManage}
	<div><Button onclick={() => start()}>Tambah rekening</Button></div>
{/if}
<Card
	description="Periksa nomor rekening ke bank sebelum dipakai, dan setiap kali ada yang mengubahnya."
>
	<DataTable
		columns={['Penerima', 'Rekening', 'Atas nama', 'Menurut bank', '']}
		{rows}
		empty="Belum ada rekening penerima."
	>
		{#snippet row(r)}
			<Table.Cell class="px-3 py-2">
				<span class="font-semibold">{r.payee_name}</span>
				<span class="block text-xs text-muted-foreground">
					Diubah {formatDateTime(r.updated_at)} oleh {r.updated_by_name}
				</span>
			</Table.Cell>
			<Table.Cell class="px-3 py-2">
				<span class="tabular-nums">{r.account_no}</span>
				<span class="block text-xs text-muted-foreground">{r.bank_name} ({r.bank_code})</span>
			</Table.Cell>
			<Table.Cell class="px-3 py-2">{r.holder_name}</Table.Cell>
			<Table.Cell class="px-3 py-2">
				{#if r.checked_name}
					{r.checked_name}
					{#if !same(r.checked_name, r.holder_name)}<Badge tone="danger">Berbeda</Badge>{/if}
				{:else}
					<span class="text-muted-foreground">Belum diperiksa</span>
				{/if}
			</Table.Cell>
			<Table.Cell class="px-3 py-2 text-right">
				{#if canManage}
					<div class="flex justify-end gap-2">
						<Button
							size="sm"
							variant="outline"
							loading={busy === r.id}
							aria-label="Periksa rekening {r.payee_name}"
							onclick={() => check(r)}
						>
							Periksa
						</Button>
						<Button
							size="sm"
							variant="outline"
							aria-label="Ubah rekening {r.payee_name}"
							onclick={() => start(r)}
						>
							{t('action.edit')}
						</Button>
					</div>
				{/if}
			</Table.Cell>
		{/snippet}
	</DataTable>
</Card>

<Dialog bind:open title={editing ? 'Ubah rekening' : 'Tambah rekening'} error={failure}>
	<form class="grid gap-4" onsubmit={save}>
		<Field label="Penerima" id="payee">
			<Select id="payee" bind:value={form.payee} disabled={editing} required>
				<option value="">Pilih</option>
				{#each payees as x (x.value)}<option value={x.value}>{x.name}</option>{/each}
			</Select>
		</Field>
		<div class="grid gap-4 sm:grid-cols-2">
			<Field label="Kode bank" id="payee-code" hint="3 angka, misalnya 008.">
				<Input id="payee-code" bind:value={form.bank_code} maxlength={11} required />
			</Field>
			<Field label="Nama bank" id="payee-bank">
				<Input id="payee-bank" bind:value={form.bank_name} required />
			</Field>
			<Field label="Nomor rekening" id="payee-number">
				<Input
					id="payee-number"
					bind:value={form.account_no}
					inputmode="numeric"
					autocomplete="off"
					required
				/>
			</Field>
			<Field label="Atas nama" id="payee-holder">
				<Input id="payee-holder" bind:value={form.holder_name} required />
			</Field>
			<Field label="Pemilik rekening" id="payee-kind">
				<Select id="payee-kind" bind:value={form.holder_kind}>
					{#each ['business', 'person'] as k (k)}
						<option value={k}>{t(`transfer.holder.${k}`)}</option>
					{/each}
				</Select>
			</Field>
		</div>
		<label class="flex items-center gap-2 text-sm">
			<Checkbox bind:checked={form.same_bank} />
			Sebank dengan rekening fasilitas
		</label>
		<FormActions loading={busy === 'save'} oncancel={() => (open = false)} />
	</form>
</Dialog>
