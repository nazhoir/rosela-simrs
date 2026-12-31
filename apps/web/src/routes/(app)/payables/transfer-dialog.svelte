<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Asks for debts to one supplier or creditor to be paid through the bank. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatRupiah, t } from '@rosela/i18n';
	import { Alert, Dialog, Field, Input, Select } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import Facts from '#lib/components/facts.svelte';
	import FormActions from '#lib/components/form-actions.svelte';
	import { session } from '#lib/session.svelte.js';
	import { rupiahInput, rupiahValue } from '../cashier/money.js';

	let { onsaved }: { onsaved: () => void } = $props();

	const params = { path: { facility_id: session.facilityId! } };
	let open = $state(false);
	let lines = $state<{ row: Schemas['Payable']; amount: string }[]>([]);
	let account = $state<Schemas['PayeeAccount'] | null>(null);
	let known = $state(false);
	let accounts = $state<Schemas['Account'][]>([]);
	let service = $state<Schemas['BankTransferService']>('online');
	let purpose = $state<Schemas['BankTransferPurpose']>('purchase');
	let account_id = $state('');
	let remark = $state('');
	let failure = $state<string | null>(null);
	let busy = $state(false);
	const total = $derived(lines.reduce((s, l) => s + rupiahValue(l.amount), 0));

	export async function start(rows: Schemas['Payable'][]) {
		lines = rows.map((row) => ({
			row,
			amount: row.outstanding.replace(/\.00$/, '').replace('.', ',')
		}));
		account = null;
		known = false;
		remark = '';
		failure = null;
		open = true;
		const [a, books] = await Promise.all([
			api.GET('/api/v1/facilities/{facility_id}/payee-accounts', { params }),
			api.GET('/api/v1/facilities/{facility_id}/finance/accounts', { params })
		]);
		if (a.error) failure = errorText(a.error);
		account =
			a.data?.items.find(
				(x) =>
					(x.supplier_id ?? null) === (rows[0]?.supplier_id ?? null) &&
					(x.creditor_id ?? null) === (rows[0]?.creditor_id ?? null)
			) ?? null;
		service = account?.same_bank ? 'internal' : 'online';
		accounts = books.data?.items.filter((x) => x.is_cash && x.is_active) ?? [];
		known = true;
	}

	async function save(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const { error } = await api.POST('/api/v1/facilities/{facility_id}/bank-transfers', {
			params,
			body: {
				service,
				purpose: service === 'online' ? purpose : undefined,
				remark: remark.trim() || undefined,
				account_id: account_id || undefined,
				lines: lines.map((l) => ({ payable_id: l.row.id, amount: rupiahInput(l.amount) }))
			}
		});
		busy = false;
		failure = error ? errorText(error) : null;
		if (error) return;
		open = false;
		onsaved();
	}
</script>

<Dialog bind:open title="Transfer lewat bank" error={failure}>
	{#if known && !account}
		<Alert>
			Rekening {lines[0]?.row.owed_to} belum ada. Isi dulu di tab Rekening penerima.
		</Alert>
	{:else if account}
		<form class="grid gap-4" onsubmit={save}>
			<Facts
				items={[
					['Kepada', account.payee_name],
					['Rekening', `${account.account_no}, ${account.bank_name}`],
					['Atas nama', account.holder_name],
					['Menurut bank', account.checked_name ?? 'Belum diperiksa']
				]}
			/>
			{#each lines as l (l.row.id)}
				<Field
					label={l.row.number}
					id="transfer-{l.row.id}"
					hint="Sisa {formatRupiah(l.row.outstanding)}"
				>
					<Input
						id="transfer-{l.row.id}"
						bind:value={l.amount}
						inputmode="decimal"
						autocomplete="off"
						required
					/>
				</Field>
			{/each}
			<div class="grid gap-4 sm:grid-cols-2">
				<Field label="Jalur" id="transfer-service">
					<Select id="transfer-service" bind:value={service} disabled={account.same_bank}>
						{#each account.same_bank ? ['internal'] : ['online', 'clearing', 'rtgs'] as s (s)}
							<option value={s}>{t(`transfer.service.${s}`)}</option>
						{/each}
					</Select>
				</Field>
				{#if service === 'online'}
					<Field label="Tujuan transaksi" id="transfer-purpose">
						<Select id="transfer-purpose" bind:value={purpose}>
							{#each ['purchase', 'investment', 'wealth', 'other'] as x (x)}
								<option value={x}>{t(`transfer.purpose.${x}`)}</option>
							{/each}
						</Select>
					</Field>
				{/if}
				<Field label="Lewat akun" id="transfer-account">
					<Select id="transfer-account" bind:value={account_id}>
						<option value="">Sesuai aturan transfer</option>
						{#each accounts as a (a.id)}<option value={a.id}>{a.code} {a.name}</option>{/each}
					</Select>
				</Field>
				<Field label="Berita transfer (opsional)" id="transfer-remark">
					<Input id="transfer-remark" bind:value={remark} maxlength={40} />
				</Field>
			</div>
			<p class="text-sm">
				Jumlah <strong class="tabular-nums">{formatRupiah(total.toFixed(2))}</strong>. Uang baru
				dikirim setelah orang lain menyetujuinya.
			</p>
			<FormActions loading={busy} label="Ajukan transfer" oncancel={() => (open = false)} />
		</form>
	{/if}
</Dialog>
