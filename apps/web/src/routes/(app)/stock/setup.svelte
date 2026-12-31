<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The stores and suppliers of the pharmacy. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { storeForm, storeKind, supplierForm } from '@rosela/forms';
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
	import ActiveBadge from '#lib/components/active-badge.svelte';
	import FormActions from '#lib/components/form-actions.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import { validate } from '#lib/forms.js';
	import { session } from '#lib/session.svelte.js';

	let {
		stores,
		suppliers,
		units,
		onchange
	}: {
		stores: Schemas['Store'][];
		units: Schemas['Unit'][];
		suppliers: Schemas['Supplier'][];
		onchange: () => void;
	} = $props();

	const facility_id = session.facilityId!;
	let failure = $state<string | null>(null);
	let busy = $state(false);
	let dialog = $state<'store' | 'supplier' | null>(null);

	function open(form: NonNullable<typeof dialog>) {
		failure = null;
		dialog = form;
	}

	function close() {
		dialog = null;
		failure = null;
	}

	const emptyStore = {
		code: '',
		name: '',
		kind: 'dispensary',
		serves_outpatient: false,
		unit_ids: [] as string[]
	};
	let storeEdit = $state<string | null>(null);
	let store = $state({ ...emptyStore });
	let storeErrors = $state<Record<string, string>>({});
	async function saveStore(e: SubmitEvent) {
		e.preventDefault();
		const v = validate(storeForm, store);
		storeErrors = v.errors ?? {};
		if (!v.data) return;
		busy = true;
		const current = stores.find((s) => s.id === storeEdit);
		const body = {
			...v.data,
			unit_ids: store.unit_ids,
			is_active: current?.is_active ?? true
		};
		const { error } = storeEdit
			? await api.PUT('/api/v1/facilities/{facility_id}/pharmacy/stores/{store_id}', {
					params: { path: { facility_id, store_id: storeEdit } },
					body
				})
			: await api.POST('/api/v1/facilities/{facility_id}/pharmacy/stores', {
					params: { path: { facility_id } },
					body
				});
		busy = false;
		if (error) failure = errorText(error);
		else {
			close();
			onchange();
		}
	}
	function startStore(s?: Schemas['Store']) {
		storeErrors = {};
		storeEdit = s?.id ?? null;
		store = s
			? {
					code: s.code,
					name: s.name,
					kind: s.kind,
					serves_outpatient: s.serves_outpatient,
					unit_ids: [...s.unit_ids]
				}
			: { ...emptyStore, unit_ids: [] };
		open('store');
	}
	async function toggleStore(s: Schemas['Store']) {
		const { error } = await api.PUT('/api/v1/facilities/{facility_id}/pharmacy/stores/{store_id}', {
			params: { path: { facility_id, store_id: s.id } },
			body: {
				...s,
				is_active: !s.is_active,
				serves_outpatient: s.is_active ? false : s.serves_outpatient
			}
		});
		if (error) failure = errorText(error);
		else {
			failure = null;
			onchange();
		}
	}

	const emptySupplier = { code: '', name: '', phone: '', address: '', payment_days: '30' };
	let supplierEdit = $state<string | null>(null);
	let supplier = $state({ ...emptySupplier });
	let supplierErrors = $state<Record<string, string>>({});
	function startSupplier(s?: Schemas['Supplier']) {
		supplierErrors = {};
		supplierEdit = s?.id ?? null;
		supplier = s
			? {
					code: s.code,
					name: s.name,
					phone: s.phone ?? '',
					address: s.address ?? '',
					payment_days: String(s.payment_days)
				}
			: { ...emptySupplier };
		open('supplier');
	}
	async function saveSupplier(e: SubmitEvent) {
		e.preventDefault();
		const v = validate(supplierForm, supplier);
		supplierErrors = v.errors ?? {};
		if (!v.data) return;
		busy = true;
		const current = suppliers.find((s) => s.id === supplierEdit);
		const body = {
			...v.data,
			is_active: current?.is_active ?? true,
			payment_days: Number(supplier.payment_days)
		};
		const { error } = supplierEdit
			? await api.PUT('/api/v1/facilities/{facility_id}/pharmacy/suppliers/{supplier_id}', {
					params: { path: { facility_id, supplier_id: supplierEdit } },
					body
				})
			: await api.POST('/api/v1/facilities/{facility_id}/pharmacy/suppliers', {
					params: { path: { facility_id } },
					body
				});
		busy = false;
		if (error) failure = errorText(error);
		else {
			close();
			onchange();
		}
	}
</script>

<FormError message={dialog ? null : failure} />
<div class="grid gap-4 lg:grid-cols-2">
	<Card
		title="Gudang dan depo"
		description="Gudang menerima barang dari pemasok. Depo melayani pasien; satu depo bisa ditandai melayani rawat jalan."
	>
		{#snippet actions()}
			<Button size="sm" onclick={() => startStore()}>Tambah gudang</Button>
		{/snippet}
		<div>
			<DataTable columns={['Kode', 'Nama', 'Jenis', 'Status', '']} rows={stores}>
				{#snippet row(s)}
					<Table.Cell class="px-3 py-2 font-mono text-xs">{s.code}</Table.Cell>
					<Table.Cell class="px-3 py-2">
						{s.name}
						{#if s.serves_outpatient}<Badge tone="primary">Rawat jalan</Badge>{/if}
						{#if s.unit_ids.length > 0}
							<span class="block text-xs text-muted-foreground">
								{units
									.filter((u) => s.unit_ids.includes(u.id))
									.map((u) => u.name)
									.join(', ')}
							</span>
						{/if}
					</Table.Cell>
					<Table.Cell class="px-3 py-2">{t(`store.kind.${s.kind}`)}</Table.Cell>
					<Table.Cell class="px-3 py-2">
						<ActiveBadge active={s.is_active} />
					</Table.Cell>
					<Table.Cell class="px-3 py-2 text-right">
						<Button size="sm" variant="ghost" onclick={() => startStore(s)}>Ubah</Button>
						<Button size="sm" variant="ghost" onclick={() => toggleStore(s)}>
							{s.is_active ? 'Nonaktifkan' : 'Aktifkan'}
						</Button>
					</Table.Cell>
				{/snippet}
			</DataTable>
		</div>
	</Card>
	<Card title="Pemasok" description="Pedagang besar farmasi (PBF) atau distributor.">
		{#snippet actions()}
			<Button size="sm" onclick={() => startSupplier()}>Tambah pemasok</Button>
		{/snippet}
		<div>
			<DataTable columns={['Kode', 'Nama', 'Telepon', '']} rows={suppliers}>
				{#snippet row(s)}
					<Table.Cell class="px-3 py-2 font-mono text-xs">{s.code}</Table.Cell>
					<Table.Cell class="px-3 py-2">{s.name}</Table.Cell>
					<Table.Cell class="px-3 py-2">{s.phone ?? '-'}</Table.Cell>
					<Table.Cell class="px-3 py-2 text-right">
						<Button size="sm" variant="ghost" onclick={() => startSupplier(s)}>Ubah</Button>
					</Table.Cell>
				{/snippet}
			</DataTable>
		</div>
	</Card>
</div>

<Dialog
	open={dialog === 'store'}
	title={storeEdit ? 'Ubah gudang' : 'Tambah gudang atau depo'}
	error={failure}
	onclose={close}
>
	<form class="grid gap-4" onsubmit={saveStore} novalidate>
		<div class="grid gap-4 sm:grid-cols-2">
			<Field label="Kode" id="s-code" error={storeErrors.code}>
				<Input id="s-code" bind:value={store.code} disabled={!!storeEdit} />
			</Field>
			<Field label="Nama" id="s-name" error={storeErrors.name}>
				<Input id="s-name" bind:value={store.name} />
			</Field>
			<Field label="Jenis" id="s-kind">
				<Select id="s-kind" bind:value={store.kind}>
					{#each storeKind.options as k (k)}<option value={k}>
							{t(`store.kind.${k}`)}
						</option>{/each}
				</Select>
			</Field>
			<label class="flex min-h-11 items-center gap-2 self-end text-sm">
				<Checkbox bind:checked={store.serves_outpatient} /> Melayani resep rawat jalan
			</label>
		</div>
		<fieldset class="grid gap-2">
			<legend class="text-sm font-medium">Unit yang dilayani</legend>
			<p class="text-xs text-muted-foreground">
				Resep dari unit ini mengambil stok di sini. Unit yang tidak dipilih di gudang mana pun
				dilayani depo rawat jalan.
			</p>
			<div class="grid max-h-56 gap-1 overflow-y-auto sm:grid-cols-2">
				{#each units as u (u.id)}
					<label class="flex min-h-9 items-center gap-2 text-sm">
						<Checkbox
							bind:checked={
								() => store.unit_ids.includes(u.id),
								(on) =>
									(store.unit_ids = on
										? [...store.unit_ids, u.id]
										: store.unit_ids.filter((id) => id !== u.id))
							}
						/>
						{u.name}
					</label>
				{/each}
			</div>
		</fieldset>
		<FormActions
			label={storeEdit ? t('action.save') : t('action.add')}
			loading={busy}
			oncancel={close}
		/>
	</form>
</Dialog>

<Dialog
	open={dialog === 'supplier'}
	title={supplierEdit ? 'Ubah pemasok' : 'Tambah pemasok'}
	error={failure}
	onclose={close}
>
	<form class="grid gap-4" onsubmit={saveSupplier} novalidate>
		<div class="grid gap-4 sm:grid-cols-2">
			<Field label="Kode" id="p-code" error={supplierErrors.code}>
				<Input id="p-code" bind:value={supplier.code} disabled={!!supplierEdit} />
			</Field>
			<Field label="Nama" id="p-name" error={supplierErrors.name}>
				<Input id="p-name" bind:value={supplier.name} />
			</Field>
			<Field label="Telepon" id="p-phone" error={supplierErrors.phone}>
				<Input id="p-phone" bind:value={supplier.phone} />
			</Field>
			<Field label="Alamat" id="p-address" error={supplierErrors.address}>
				<Input id="p-address" bind:value={supplier.address} />
			</Field>
			<Field label="Jangka waktu bayar (hari)" id="p-days">
				<Input
					id="p-days"
					type="number"
					min="0"
					max="365"
					bind:value={supplier.payment_days}
					required
				/>
			</Field>
		</div>
		<FormActions
			label={supplierEdit ? t('action.save') : t('action.add')}
			loading={busy}
			oncancel={close}
		/>
	</form>
</Dialog>
