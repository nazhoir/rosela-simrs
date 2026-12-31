<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Sells goods of the shop, paid at once or owed. A barcode scanner types
     the code of an item and Enter, which adds it. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatRupiah, t } from '@rosela/i18n';
	import { Button, Dialog, Field, Input, Select } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import { given } from '#lib/forms.js';
	import { session } from '#lib/session.svelte.js';
	import { rupiahInput, rupiahValue } from '../cashier/money.js';

	let {
		onclose,
		onsold
	}: { onclose: () => void; onsold: (sale: Schemas['ShopSaleDetail']) => void } = $props();

	const facility_id = session.facilityId!;
	const canDiscount = session.can('billing.adjustment.manage');
	let shelf = $state<Schemas['ShopItem'][]>([]);
	let members = $state<Schemas['ShopMember'][]>([]);
	let lines = $state<{ item: Schemas['ShopItem']; quantity: string }[]>([]);
	let q = $state('');
	let form = $state({
		member_id: '',
		buyer_name: '',
		discount: '',
		method: 'cash' as Schemas['MoneyMethod'] | 'receivable',
		reference: '',
		due_on: '',
		note: ''
	});
	let failure = $state<string | null>(null);
	let busy = $state(false);

	async function loadShelf() {
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/shop/items', {
			params: { path: { facility_id } }
		});
		if (!data) {
			failure = errorText(error);
			return;
		}
		shelf = data.items.filter((i) => i.is_active);
		// A price that changed while the dialog was open shows on the lines.
		for (const l of lines) l.item = shelf.find((i) => i.id === l.item.id) ?? l.item;
	}
	$effect(() => {
		void loadShelf();
		void api
			.GET('/api/v1/facilities/{facility_id}/shop/members', { params: { path: { facility_id } } })
			.then(({ data }) => (members = (data?.items ?? []).filter((m) => m.is_active)));
	});

	const found = $derived.by(() => {
		const asked = q.trim().toLowerCase();
		if (!asked) return [];
		return shelf.filter((i) => `${i.code} ${i.name}`.toLowerCase().includes(asked)).slice(0, 8);
	});

	function add(item: Schemas['ShopItem']) {
		const line = lines.find((l) => l.item.id === item.id);
		if (line) line.quantity = String(amount(line.quantity) + 1);
		else lines.push({ item, quantity: '1' });
		q = '';
	}
	function enter(e: KeyboardEvent) {
		if (e.key !== 'Enter') return;
		e.preventDefault();
		const asked = q.trim().toLowerCase();
		const item = shelf.find((i) => i.code.toLowerCase() === asked) ?? found[0];
		if (asked && item) add(item);
	}

	const amount = (typed: string) => Number(typed.trim().replace(',', '.')) || 0;
	/** The server adds up the same way: in cents, half a cent goes up. */
	const worth = (quantity: number, price: number) =>
		Math.round((Math.round(price * 100) * Math.round(quantity * 1000)) / 1000) / 100;
	const member = $derived(members.find((m) => m.id === form.member_id));
	const itemsTotal = $derived(
		lines.reduce((s, l) => s + worth(amount(l.quantity), Number(l.item.price)), 0)
	);
	/** In whole rupiah, rounded down. */
	const memberDiscount = $derived(
		Math.floor(
			(Math.round(itemsTotal * 100) * Math.round(Number(member?.discount_percent ?? 0) * 100)) / 1e6
		)
	);
	const total = $derived(itemsTotal - memberDiscount - rupiahValue(form.discount));
	const owed = $derived(form.method === 'receivable');

	async function save(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const { data, error } = await api.POST('/api/v1/facilities/{facility_id}/shop/sales', {
			params: { path: { facility_id } },
			body: {
				member_id: form.member_id || undefined,
				buyer_name: given(form.buyer_name),
				lines: lines.map((l) => ({
					item_id: l.item.id,
					quantity: l.quantity.trim().replace(',', '.')
				})),
				discount: rupiahInput(form.discount) || undefined,
				method: form.method === 'receivable' ? undefined : form.method,
				reference: owed || form.method === 'cash' ? undefined : form.reference,
				due_on: owed && form.due_on ? form.due_on : undefined,
				note: given(form.note),
				expected_total: total.toFixed(2)
			}
		});
		busy = false;
		if (!data) {
			failure = errorText(error);
			void loadShelf();
			return;
		}
		onsold(data);
	}
</script>

<Dialog open title="Penjualan toko" size="lg" error={failure} {onclose}>
	<form class="grid gap-4" onsubmit={save}>
		<Field label="Tambah barang" id="shop-item" hint="Ketik nama, atau pindai kode barang.">
			<Input id="shop-item" bind:value={q} onkeydown={enter} autocomplete="off" />
		</Field>
		{#if found.length > 0}
			<div class="grid gap-1 rounded-lg border p-1">
				{#each found as i (i.id)}
					<Button variant="ghost" class="h-auto justify-between py-2" onclick={() => add(i)}>
						<span class="text-left">
							{i.name}
							<span class="block font-mono text-xs text-muted-foreground">{i.code}</span>
						</span>
						<span class="text-right text-sm tabular-nums">
							{formatRupiah(i.price)}
							<span class="block text-xs text-muted-foreground">
								stok {Number(i.quantity)}
								{i.unit}
							</span>
						</span>
					</Button>
				{/each}
			</div>
		{/if}
		{#each lines as line (line.item.id)}
			<div class="flex flex-wrap items-center gap-2 rounded-lg border p-3">
				<span class="min-w-40 flex-1 text-sm">
					<span class="font-medium">{line.item.name}</span>
					<span class="block text-xs text-muted-foreground">
						{formatRupiah(line.item.price)} per {line.item.unit} · stok {Number(line.item.quantity)}
					</span>
				</span>
				<div class="w-24">
					<Input
						bind:value={line.quantity}
						inputmode="decimal"
						aria-label="Jumlah {line.item.name}"
					/>
				</div>
				<Button size="sm" variant="ghost" onclick={() => (lines = lines.filter((l) => l !== line))}>
					Hapus
				</Button>
			</div>
		{/each}

		<div class="grid gap-4 sm:grid-cols-2">
			<Field label="Anggota" id="shop-member">
				<Select id="shop-member" bind:value={form.member_id}>
					<option value="">Bukan anggota</option>
					{#each members as m (m.id)}<option value={m.id}>{m.code} {m.name}</option>{/each}
				</Select>
			</Field>
			<Field label="Nama pembeli" id="shop-buyer">
				<Input
					id="shop-buyer"
					bind:value={form.buyer_name}
					required={owed && !form.member_id}
					placeholder={member?.name ?? 'Umum'}
					autocomplete="off"
				/>
			</Field>
			<Field label="Pembayaran" id="shop-method">
				<Select id="shop-method" bind:value={form.method}>
					{#each ['cash', 'edc', 'transfer', 'receivable'] as const as m (m)}
						<option value={m}>{t(`payment.method.${m}`)}</option>
					{/each}
				</Select>
			</Field>
			{#if owed}
				<Field label="Jatuh tempo (opsional)" id="shop-due">
					<Input id="shop-due" type="date" bind:value={form.due_on} />
				</Field>
			{:else if form.method !== 'cash'}
				<Field
					label={form.method === 'edc' ? 'Kode approval EDC' : 'Referensi transfer'}
					id="shop-reference"
				>
					<Input id="shop-reference" bind:value={form.reference} required autocomplete="off" />
				</Field>
			{/if}
			{#if canDiscount}
				<Field label="Potongan (Rp)" id="shop-discount">
					<Input id="shop-discount" bind:value={form.discount} inputmode="decimal" />
				</Field>
			{/if}
			<Field label="Catatan" id="shop-note">
				<Input id="shop-note" bind:value={form.note} autocomplete="off" />
			</Field>
		</div>

		<dl class="grid grid-cols-[1fr_auto] gap-x-4 gap-y-1 text-sm">
			{#if memberDiscount > 0}
				<dt>Potongan anggota</dt>
				<dd class="text-right tabular-nums">-{formatRupiah(memberDiscount.toFixed(2))}</dd>
			{/if}
			<dt class="text-base font-bold">Total</dt>
			<dd class="text-right text-base font-bold tabular-nums">{formatRupiah(total.toFixed(2))}</dd>
		</dl>
		<FormActions
			label="Simpan penjualan"
			loading={busy}
			disabled={lines.length === 0 || total < 0}
			oncancel={onclose}
		/>
	</form>
</Dialog>
