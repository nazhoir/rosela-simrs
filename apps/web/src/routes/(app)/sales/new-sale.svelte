<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- A new sale: who buys, what, and how it is paid. The server prices the
     goods each time the list changes. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatRupiah, t } from '@rosela/i18n';
	import { Badge, Button, Dialog, Field, Input, Select } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import CodeSearch from '#lib/components/code-search.svelte';
	import FormActions from '#lib/components/form-actions.svelte';
	import { today } from '#lib/format.js';
	import { given } from '#lib/forms.js';
	import { session } from '#lib/session.svelte.js';
	import { rupiahInput, rupiahValue } from '../cashier/money.js';

	let {
		open,
		onclose,
		onsold
	}: {
		open: boolean;
		onclose: () => void;
		onsold: (sale: Schemas['SaleDetail']) => void;
	} = $props();

	type Line = {
		drug: Schemas['Drug'];
		quantity: string;
		compound: string;
		instructions: string;
	};
	const facility_id = session.facilityId!;
	const canDiscount = session.can('billing.adjustment.manage');
	const blank = () => ({
		kind: 'otc' as Schemas['SaleKind'],
		buyer_name: '',
		buyer_phone: '',
		prescriber: '',
		prescription_no: '',
		prescribed_on: today(),
		pharmacist_reason: '',
		note: '',
		compounding_fee: '',
		discount: '',
		method: 'cash' as Schemas['MoneyMethod'] | 'receivable',
		reference: '',
		guarantor_id: '',
		due_on: ''
	});
	let form = $state(blank());
	let lines = $state<Line[]>([]);
	let store_id = $state('');
	let stores = $state<Schemas['Store'][]>([]);
	let guarantors = $state<Schemas['Guarantor'][]>([]);
	let quote = $state<Schemas['SaleQuote'] | null>(null);
	let quoteFailure = $state<string | null>(null);
	let failure = $state<string | null>(null);
	let busy = $state(false);

	const outside = $derived(form.kind === 'outside_prescription');
	const needsReason = $derived(
		!outside &&
			lines.some((l) => l.drug.drug_class === 'prescription' || l.drug.drug_class === 'precursor')
	);
	const total = $derived(
		quote
			? Number(quote.items_total) +
					Number(quote.service_fee) +
					rupiahValue(form.compounding_fee) -
					rupiahValue(form.discount)
			: 0
	);

	$effect(() => {
		if (!open || stores.length > 0) return;
		const params = { path: { facility_id } };
		void api.GET('/api/v1/facilities/{facility_id}/pharmacy/stores', { params }).then((r) => {
			stores = r.data?.items.filter((s) => s.is_active) ?? [];
			store_id = (stores.find((s) => s.serves_outpatient) ?? stores[0])?.id ?? '';
		});
		void api.GET('/api/v1/facilities/{facility_id}/guarantors', { params }).then((r) => {
			guarantors = r.data?.items.filter((g) => g.is_active) ?? [];
		});
	});

	const items = () =>
		lines.map((l) => ({
			drug_id: l.drug.id,
			quantity: l.quantity.trim().replace(',', '.'),
			compound: outside ? given(l.compound) : undefined,
			instructions: given(l.instructions)
		}));

	// The price follows the list after a short pause in typing.
	$effect(() => {
		const body = { kind: form.kind, store_id, items: items() };
		if (!store_id || lines.length === 0 || body.items.some((i) => !(Number(i.quantity) > 0))) {
			quote = null;
			return;
		}
		const timer = setTimeout(async () => {
			const { data, error } = await api.POST(
				'/api/v1/facilities/{facility_id}/pharmacy/sales/quote',
				{ params: { path: { facility_id } }, body }
			);
			quote = data ?? null;
			quoteFailure = error ? errorText(error) : null;
		}, 250);
		return () => clearTimeout(timer);
	});

	async function search(q: string) {
		const { data } = await api.GET('/api/v1/facilities/{facility_id}/drugs', {
			params: { path: { facility_id }, query: { q, payer: 'self_pay' } }
		});
		return data?.items ?? [];
	}

	async function save(e: SubmitEvent) {
		e.preventDefault();
		if (!quote) return;
		busy = true;
		const owed = form.method === 'receivable';
		const { data, error } = await api.POST('/api/v1/facilities/{facility_id}/pharmacy/sales', {
			params: { path: { facility_id } },
			body: {
				kind: form.kind,
				store_id,
				buyer_name: form.buyer_name,
				buyer_phone: given(form.buyer_phone),
				prescriber: outside ? given(form.prescriber) : undefined,
				prescription_no: outside ? given(form.prescription_no) : undefined,
				prescribed_on: outside ? form.prescribed_on || undefined : undefined,
				pharmacist_reason: needsReason ? given(form.pharmacist_reason) : undefined,
				note: given(form.note),
				items: items(),
				compounding_fee: rupiahInput(form.compounding_fee) || undefined,
				discount: rupiahInput(form.discount) || undefined,
				expected_total: total.toFixed(2),
				method: form.method === 'receivable' ? undefined : form.method,
				reference: owed || form.method === 'cash' ? undefined : form.reference,
				guarantor_id: owed && form.guarantor_id ? form.guarantor_id : undefined,
				due_on: owed && form.due_on ? form.due_on : undefined
			}
		});
		busy = false;
		if (!data) {
			failure = errorText(error);
			return;
		}
		failure = null;
		form = blank();
		lines = [];
		onsold(data);
	}
</script>

<Dialog {open} title="Penjualan baru" size="lg" error={failure ?? quoteFailure} {onclose}>
	<form class="grid gap-4" onsubmit={save}>
		<div class="grid gap-4 sm:grid-cols-2">
			<Field label="Jenis" id="sale-kind">
				<Select id="sale-kind" bind:value={form.kind}>
					<option value="otc">{t('sale.kind.otc')}</option>
					<option value="outside_prescription">{t('sale.kind.outside_prescription')}</option>
				</Select>
			</Field>
			<Field label="Dari depo" id="sale-store">
				<Select id="sale-store" bind:value={store_id} required>
					{#each stores as s (s.id)}<option value={s.id}>{s.name}</option>{/each}
				</Select>
			</Field>
			<Field label={outside ? 'Nama pasien' : 'Nama pembeli'} id="sale-buyer">
				<Input id="sale-buyer" bind:value={form.buyer_name} required autocomplete="off" />
			</Field>
			<Field label="Telepon (opsional)" id="sale-phone">
				<Input id="sale-phone" bind:value={form.buyer_phone} autocomplete="off" />
			</Field>
			{#if outside}
				<Field label="Dokter penulis resep" id="sale-prescriber">
					<Input id="sale-prescriber" bind:value={form.prescriber} required autocomplete="off" />
				</Field>
				<div class="grid grid-cols-2 gap-3">
					<Field label="Nomor resep" id="sale-rx">
						<Input id="sale-rx" bind:value={form.prescription_no} autocomplete="off" />
					</Field>
					<Field label="Tanggal resep" id="sale-rx-date">
						<Input id="sale-rx-date" type="date" bind:value={form.prescribed_on} />
					</Field>
				</div>
			{/if}
		</div>

		<CodeSearch
			inline
			id="sale-drug"
			label="Tambah obat atau BMHP"
			{search}
			pick={(drug) => lines.push({ drug, quantity: '1', compound: '', instructions: '' })}
			key={(d) => d.id}
		>
			{#snippet item(d)}{d.name}
				{d.strength ?? ''}
				<span class="text-muted-foreground">
					· {d.drug_class ? t(`drug.class.${d.drug_class}`) : t(`drug.kind.${d.kind}`)}
				</span>{/snippet}
		</CodeSearch>
		{#each lines as line, n (n)}
			<div class="grid gap-2 rounded-lg border p-3">
				<div class="flex flex-wrap items-center gap-2">
					<span class="min-w-40 flex-1 text-sm">
						<span class="font-medium">{line.drug.name} {line.drug.strength ?? ''}</span>
						{#if line.drug.high_alert}<Badge tone="danger">High alert</Badge>{/if}
						{#if quote?.items[n]}
							<span class="block text-xs text-muted-foreground">
								{formatRupiah(quote.items[n].unit_price)} per {line.drug.unit} · stok
								{Number(quote.items[n].available)}
							</span>
						{/if}
					</span>
					<div class="w-24">
						<Input
							bind:value={line.quantity}
							inputmode="decimal"
							aria-label="Jumlah {line.drug.name}"
						/>
					</div>
					<Button
						size="sm"
						variant="ghost"
						onclick={() => (lines = lines.filter((l) => l !== line))}
					>
						Hapus
					</Button>
				</div>
				<div class="grid gap-2 {outside ? 'sm:grid-cols-2' : ''}">
					<Input
						bind:value={line.instructions}
						placeholder="Aturan pakai untuk etiket"
						aria-label="Aturan pakai {line.drug.name}"
					/>
					{#if outside}
						<Input
							bind:value={line.compound}
							placeholder="Nama racikan, sama untuk obat yang dicampur"
							aria-label="Racikan {line.drug.name}"
						/>
					{/if}
				</div>
			</div>
		{/each}

		{#if needsReason}
			<Field
				label="Alasan apoteker"
				id="sale-reason"
				hint="Ada obat keras tanpa resep. Penyerahannya menjadi tanggung jawab apoteker."
			>
				<Input id="sale-reason" bind:value={form.pharmacist_reason} required />
			</Field>
		{/if}

		<div class="grid gap-4 sm:grid-cols-2">
			{#if outside}
				<Field label="Biaya racik (Rp)" id="sale-compounding">
					<Input id="sale-compounding" bind:value={form.compounding_fee} inputmode="decimal" />
				</Field>
			{/if}
			{#if canDiscount}
				<Field label="Potongan (Rp)" id="sale-discount">
					<Input id="sale-discount" bind:value={form.discount} inputmode="decimal" />
				</Field>
			{/if}
			<Field label="Pembayaran" id="sale-method">
				<Select id="sale-method" bind:value={form.method}>
					{#each ['cash', 'edc', 'transfer', 'receivable'] as const as m (m)}
						<option value={m}>{t(`payment.method.${m}`)}</option>
					{/each}
				</Select>
			</Field>
			{#if form.method === 'edc' || form.method === 'transfer'}
				<Field
					label={form.method === 'edc' ? 'Kode approval EDC' : 'Referensi transfer'}
					id="sale-reference"
				>
					<Input id="sale-reference" bind:value={form.reference} required autocomplete="off" />
				</Field>
			{:else if form.method === 'receivable'}
				<Field label="Ditagihkan ke" id="sale-guarantor">
					<Select id="sale-guarantor" bind:value={form.guarantor_id}>
						<option value="">Pembeli sendiri</option>
						{#each guarantors as g (g.id)}<option value={g.id}>{g.name}</option>{/each}
					</Select>
				</Field>
				<Field label="Jatuh tempo (opsional)" id="sale-due">
					<Input id="sale-due" type="date" bind:value={form.due_on} />
				</Field>
			{/if}
			<Field label="Catatan" id="sale-note">
				<Input id="sale-note" bind:value={form.note} />
			</Field>
		</div>

		{#if quote}
			<dl class="grid grid-cols-[1fr_auto] gap-x-4 gap-y-1 text-sm">
				<dt>Obat</dt>
				<dd class="text-right tabular-nums">{formatRupiah(quote.items_total)}</dd>
				{#if Number(quote.service_fee) > 0}
					<dt>Embalase dan tuslah</dt>
					<dd class="text-right tabular-nums">{formatRupiah(quote.service_fee)}</dd>
				{/if}
				<dt class="text-base font-bold">Total</dt>
				<dd class="text-right text-base font-bold tabular-nums">
					{formatRupiah(total.toFixed(2))}
				</dd>
			</dl>
		{/if}
		<FormActions
			label="Simpan penjualan"
			loading={busy}
			disabled={!quote || total < 0}
			oncancel={onclose}
		/>
	</form>
</Dialog>
