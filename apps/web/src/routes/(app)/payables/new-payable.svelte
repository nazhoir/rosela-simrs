<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- A debt that no goods receipt made: a loan, a cost that is paid later, or
     an invoice from before Rosela. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
	import { Dialog, Field, Input, Select, Textarea } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import { today } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';
	import { rupiahInput } from '../cashier/money.js';

	let { onsaved }: { onsaved: () => void } = $props();

	const params = { path: { facility_id: session.facilityId! } };
	const blank = () => ({
		kind: 'expense' as Schemas['PayableKind'],
		domain: 'pharmacy' as Schemas['PurchaseDomain'],
		supplier_id: '',
		creditor_id: '',
		account_id: '',
		invoice_no: '',
		description: '',
		amount: '',
		issued_on: today(),
		due_on: ''
	});
	let open = $state(false);
	let form = $state(blank());
	let suppliers = $state<Schemas['Supplier'][]>([]);
	let creditors = $state<Schemas['Creditor'][]>([]);
	let accounts = $state<Schemas['Account'][]>([]);
	let failure = $state<string | null>(null);
	let busy = $state(false);
	const purchase = $derived(form.kind === 'purchase');
	const choices = $derived(
		accounts.filter(
			(a) =>
				a.is_active &&
				(form.kind === 'loan' ? a.is_cash : !a.is_cash && ['expense', 'asset'].includes(a.kind))
		)
	);

	export async function start() {
		form = blank();
		failure = null;
		open = true;
		const [s, c, a] = await Promise.all([
			api.GET('/api/v1/facilities/{facility_id}/pharmacy/suppliers', { params }),
			api.GET('/api/v1/facilities/{facility_id}/creditors', { params }),
			api.GET('/api/v1/facilities/{facility_id}/finance/accounts', { params })
		]);
		suppliers = s.data?.items.filter((x) => x.is_active) ?? [];
		creditors = c.data?.items.filter((x) => x.is_active) ?? [];
		accounts = a.data?.items ?? [];
	}

	async function save(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const { error } = await api.POST('/api/v1/facilities/{facility_id}/payables', {
			params,
			body: {
				kind: form.kind,
				domain: purchase ? form.domain : null,
				supplier_id: purchase ? form.supplier_id : null,
				creditor_id: purchase ? null : form.creditor_id,
				account_id: form.account_id || null,
				invoice_no: form.invoice_no || undefined,
				description: form.description,
				amount: rupiahInput(form.amount),
				issued_on: form.issued_on,
				due_on: form.due_on || null
			}
		});
		busy = false;
		failure = error ? errorText(error) : null;
		if (error) return;
		open = false;
		onsaved();
	}
</script>

<Dialog
	bind:open
	title="Catat utang lain"
	description="Faktur dari barang yang diterima di Rosela tidak perlu dicatat lagi di sini."
	error={failure}
>
	<form class="grid gap-4" onsubmit={save}>
		<div class="grid gap-4 sm:grid-cols-2">
			<Field label="Jenis" id="new-kind">
				<Select id="new-kind" bind:value={form.kind} onchange={() => (form.account_id = '')}>
					{#each ['expense', 'loan', 'purchase'] as k (k)}
						<option value={k}>{t(`payable.kind.${k}`)}</option>
					{/each}
				</Select>
			</Field>
			{#if purchase}
				<Field label="Pemasok" id="new-supplier">
					<Select id="new-supplier" bind:value={form.supplier_id} required>
						<option value="">Pilih pemasok</option>
						{#each suppliers as s (s.id)}<option value={s.id}>{s.name}</option>{/each}
					</Select>
				</Field>
				<Field label="Barang" id="new-domain">
					<Select id="new-domain" bind:value={form.domain}>
						{#each ['pharmacy', 'general', 'kitchen', 'asset', 'shop'] as d (d)}
							<option value={d}>{t(`supply.domain.${d}`)}</option>
						{/each}
					</Select>
				</Field>
			{:else}
				<Field label="Kepada" id="new-creditor">
					<Select id="new-creditor" bind:value={form.creditor_id} required>
						<option value="">
							{creditors.length ? 'Pilih pemberi utang' : 'Tambahkan dulu di Pemberi utang lain'}
						</option>
						{#each creditors as c (c.id)}<option value={c.id}>{c.name}</option>{/each}
					</Select>
				</Field>
			{/if}
			<Field label="Nominal (Rp)" id="new-amount">
				<Input id="new-amount" bind:value={form.amount} inputmode="decimal" required />
			</Field>
			<Field
				label={form.kind === 'loan'
					? 'Uangnya masuk ke akun'
					: purchase
						? 'Dicatat di akun (opsional)'
						: 'Dicatat di akun'}
				id="new-account"
			>
				<Select id="new-account" bind:value={form.account_id} required={!purchase}>
					<option value="">{purchase ? 'Sesuai aturan posting' : 'Pilih akun'}</option>
					{#each choices as a (a.id)}<option value={a.id}>{a.code} {a.name}</option>{/each}
				</Select>
			</Field>
			<Field label="Nomor faktur atau perjanjian (opsional)" id="new-invoice">
				<Input id="new-invoice" bind:value={form.invoice_no} />
			</Field>
			<Field label="Tanggal" id="new-issued">
				<Input id="new-issued" type="date" max={today()} bind:value={form.issued_on} required />
			</Field>
			<Field label="Jatuh tempo (opsional)" id="new-due">
				<Input id="new-due" type="date" min={form.issued_on} bind:value={form.due_on} />
			</Field>
		</div>
		<Field label="Keterangan" id="new-description">
			<Textarea id="new-description" rows={2} bind:value={form.description} required />
		</Field>
		<FormActions loading={busy} oncancel={() => (open = false)} />
	</form>
</Dialog>
