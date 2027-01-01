<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- What parking costs, and the cards with a barcode. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatRupiah, t } from '@rosela/i18n';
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
	import { given } from '#lib/forms.js';
	import { session } from '#lib/session.svelte.js';

	const facility_id = session.facilityId!;
	const params = { path: { facility_id } };
	let rates = $state<Schemas['ParkingRate'][]>([]);
	let cards = $state<Schemas['ParkingCard'][]>([]);
	let rate = $state<{
		id: string;
		name: string;
		unit: Schemas['ParkingUnit'];
		price: string;
		is_active: boolean;
	} | null>(null);
	let card = $state<{ id: string; number: string; barcode: string; is_active: boolean } | null>(
		null
	);
	let failure = $state<string | null>(null);
	let busy = $state(false);

	async function load() {
		const [a, b] = await Promise.all([
			api.GET('/api/v1/facilities/{facility_id}/parking/rates', { params }),
			api.GET('/api/v1/facilities/{facility_id}/parking/cards', { params })
		]);
		rates = a.data?.items ?? [];
		cards = b.data?.items ?? [];
		failure = a.data ? null : errorText(a.error);
	}
	$effect(() => {
		void load();
	});

	async function finish(error: unknown) {
		busy = false;
		failure = error ? errorText(error) : null;
		if (failure) return;
		rate = null;
		card = null;
		await load();
	}

	async function saveRate(e: SubmitEvent) {
		e.preventDefault();
		if (!rate) return;
		busy = true;
		const { id, ...rest } = rate;
		const body = { ...rest, price: String(rest.price || 0) };
		const { error } = id
			? await api.PUT('/api/v1/facilities/{facility_id}/parking/rates/{rate_id}', {
					params: { path: { facility_id, rate_id: id } },
					body
				})
			: await api.POST('/api/v1/facilities/{facility_id}/parking/rates', { params, body });
		await finish(error);
	}

	async function saveCard(e: SubmitEvent) {
		e.preventDefault();
		if (!card) return;
		busy = true;
		const { id, ...rest } = card;
		const body = { ...rest, barcode: given(rest.barcode) };
		const { error } = id
			? await api.PUT('/api/v1/facilities/{facility_id}/parking/cards/{card_id}', {
					params: { path: { facility_id, card_id: id } },
					body
				})
			: await api.POST('/api/v1/facilities/{facility_id}/parking/cards', { params, body });
		await finish(error);
	}
</script>

{#if !rate && !card}<FormError message={failure} />{/if}
<Card title="Tarif">
	<div class="mb-3 flex justify-end">
		<Button
			onclick={() => (rate = { id: '', name: '', unit: 'hour', price: '0', is_active: true })}
		>
			Tambah tarif
		</Button>
	</div>
	<DataTable columns={['Nama', 'Harga', '']} rows={rates} empty="Belum ada tarif.">
		{#snippet row(r)}
			<Table.Cell class="px-3 py-2 font-medium">
				{r.name}
				{#if !r.is_active}<Badge>Tidak dipakai</Badge>{/if}
			</Table.Cell>
			<Table.Cell class="px-3 py-2 tabular-nums">
				{formatRupiah(r.price)} per {t(`office.unit.${r.unit}`)}
			</Table.Cell>
			<Table.Cell class="px-3 py-2 text-right">
				<Button size="sm" variant="ghost" onclick={() => (rate = { ...r })}>Ubah</Button>
			</Table.Cell>
		{/snippet}
	</DataTable>
</Card>
<Card title="Kartu parkir">
	<div class="mb-3 flex justify-end">
		<Button onclick={() => (card = { id: '', number: '', barcode: '', is_active: true })}>
			Tambah kartu
		</Button>
	</div>
	<DataTable
		columns={['Nomor', 'Barcode', 'Status', '']}
		rows={cards}
		empty="Belum ada kartu. Tanpa kartu, kendaraan dicari dari nomor karcis atau nomornya."
	>
		{#snippet row(c)}
			<Table.Cell class="px-3 py-2 font-medium">{c.number}</Table.Cell>
			<Table.Cell class="px-3 py-2 font-mono text-xs">{c.barcode}</Table.Cell>
			<Table.Cell class="px-3 py-2">
				{#if !c.is_active}
					<Badge>Tidak dipakai</Badge>
				{:else if c.in_use}
					<Badge tone="primary">Sedang dipakai</Badge>
				{:else}
					<Badge tone="success">Tersedia</Badge>
				{/if}
			</Table.Cell>
			<Table.Cell class="px-3 py-2 text-right">
				<Button size="sm" variant="ghost" onclick={() => (card = { ...c })}>Ubah</Button>
			</Table.Cell>
		{/snippet}
	</DataTable>
</Card>

{#if rate}
	<Dialog
		open
		title={rate.id ? 'Ubah tarif' : 'Tambah tarif'}
		error={failure}
		onclose={() => (rate = null)}
	>
		<form class="grid gap-4 sm:grid-cols-2" onsubmit={saveRate}>
			<Field label="Nama tarif" id="name">
				<Input id="name" required maxlength={80} bind:value={rate.name} />
			</Field>
			<Field label="Dihitung per" id="unit" hint="Jam atau hari yang sudah mulai dihitung penuh.">
				<Select id="unit" bind:value={rate.unit}>
					<option value="hour">Jam</option>
					<option value="day">Hari (24 jam)</option>
				</Select>
			</Field>
			<Field label="Harga" id="price">
				<Input id="price" type="number" min={0} step="0.01" bind:value={rate.price} />
			</Field>
			<label class="flex items-center gap-2 self-end pb-2 text-sm">
				<Checkbox bind:checked={rate.is_active} /> Dipakai
			</label>
			<div class="sm:col-span-2">
				<FormActions label="Simpan" loading={busy} oncancel={() => (rate = null)} />
			</div>
		</form>
	</Dialog>
{/if}
{#if card}
	<Dialog
		open
		title={card.id ? 'Ubah kartu' : 'Tambah kartu'}
		error={failure}
		onclose={() => (card = null)}
	>
		<form class="grid gap-4 sm:grid-cols-2" onsubmit={saveCard}>
			<Field label="Nomor kartu" id="number">
				<Input id="number" required maxlength={20} bind:value={card.number} />
			</Field>
			<Field
				label="Isi barcode (opsional)"
				id="barcode"
				hint="Kosongkan bila sama dengan nomornya."
			>
				<Input id="barcode" maxlength={60} bind:value={card.barcode} />
			</Field>
			<label class="flex items-center gap-2 text-sm">
				<Checkbox bind:checked={card.is_active} /> Dipakai
			</label>
			<div class="sm:col-span-2">
				<FormActions label="Simpan" loading={busy} oncancel={() => (card = null)} />
			</div>
		</form>
	</Dialog>
{/if}
