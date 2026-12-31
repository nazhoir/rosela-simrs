<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Registers a piece, or changes what is known about it. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
	import { Dialog, Field, Input, Select, Textarea } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import { given } from '#lib/forms.js';
	import { session } from '#lib/session.svelte.js';
	import { assetConditions, assetKinds, assetSources } from './kinds.js';

	let {
		open = $bindable(),
		asset,
		units,
		suppliers,
		onsaved
	}: {
		open: boolean;
		/** The piece to change; a new one without it. */
		asset?: Schemas['Asset'] | null;
		units: Schemas['Unit'][];
		suppliers: Schemas['Supplier'][];
		onsaved: (saved: Schemas['AssetDetail']) => void;
	} = $props();

	const facility_id = session.facilityId!;
	const texts = [
		['category', 'Kategori'],
		['brand', 'Merek'],
		['maker', 'Produsen'],
		['model', 'Tipe/model'],
		['serial_no', 'Nomor seri']
	] as const;
	const typed = (a?: Schemas['Asset'] | null) => ({
		number: a?.number ?? '',
		name: a?.name ?? '',
		kind: a?.kind ?? ('medical' as Schemas['AssetKind']),
		category: a?.category ?? '',
		brand: a?.brand ?? '',
		maker: a?.maker ?? '',
		model: a?.model ?? '',
		serial_no: a?.serial_no ?? '',
		source: a?.source ?? ('purchase' as Schemas['AssetSource']),
		supplier_id: a?.supplier_id ?? '',
		acquired_on: a?.acquired_on ?? '',
		price: a?.price ?? '',
		warranty_until: a?.warranty_until ?? '',
		maintenance_months: String(a?.maintenance_months ?? ''),
		maintenance_due: a?.maintenance_due ?? '',
		calibration_months: String(a?.calibration_months ?? ''),
		calibration_due: a?.calibration_due ?? '',
		sterile_days: String(a?.sterile_days ?? ''),
		condition: a?.condition ?? ('good' as Schemas['AssetCondition']),
		unit_id: a?.unit_id ?? '',
		place: a?.place ?? '',
		note: a?.note ?? ''
	});
	let form = $state(typed());
	let failure = $state<string | null>(null);
	let busy = $state(false);
	$effect(() => {
		if (open) {
			form = typed(asset);
			failure = null;
		}
	});
	const whole = (text: string) => (String(text).trim() ? Number(text) : undefined);

	async function save(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const body: Schemas['AssetInput'] = {
			...form,
			category: given(form.category),
			brand: given(form.brand),
			maker: given(form.maker),
			model: given(form.model),
			serial_no: given(form.serial_no),
			supplier_id: form.supplier_id || undefined,
			acquired_on: form.acquired_on || undefined,
			price: given(String(form.price)),
			warranty_until: form.warranty_until || undefined,
			maintenance_months: whole(form.maintenance_months),
			maintenance_due: form.maintenance_due || undefined,
			calibration_months: whole(form.calibration_months),
			calibration_due: form.calibration_due || undefined,
			sterile_days: form.kind === 'instrument_set' ? whole(form.sterile_days) : undefined,
			unit_id: form.unit_id || undefined,
			place: given(form.place),
			note: given(form.note)
		};
		const { data, error } = asset
			? await api.PUT('/api/v1/facilities/{facility_id}/assets/{asset_id}', {
					params: { path: { facility_id, asset_id: asset.id } },
					body
				})
			: await api.POST('/api/v1/facilities/{facility_id}/assets', {
					params: { path: { facility_id } },
					body
				});
		busy = false;
		failure = error ? errorText(error) : null;
		if (data) {
			open = false;
			onsaved(data);
		}
	}
</script>

<Dialog bind:open title={asset ? 'Ubah aset' : 'Daftarkan aset'} error={failure}>
	<form class="grid gap-4" onsubmit={save}>
		<div class="grid max-h-[60vh] gap-4 overflow-y-auto sm:grid-cols-2">
			<Field label="Nomor inventaris" id="number">
				<Input id="number" bind:value={form.number} required />
			</Field>
			<Field label="Nama" id="asset-name">
				<Input id="asset-name" bind:value={form.name} required />
			</Field>
			<Field label="Jenis" id="asset-kind">
				<Select id="asset-kind" bind:value={form.kind}>
					{#each assetKinds as k (k)}<option value={k}>{t(`asset.kind.${k}`)}</option>{/each}
				</Select>
			</Field>
			{#each texts as [key, label] (key)}
				<Field label="{label} (opsional)" id="asset-{key}">
					<Input id="asset-{key}" bind:value={form[key]} />
				</Field>
			{/each}
			<Field label="Asal" id="asset-source">
				<Select id="asset-source" bind:value={form.source}>
					{#each assetSources as s (s)}<option value={s}>{t(`asset.source.${s}`)}</option>{/each}
				</Select>
			</Field>
			{#if suppliers.length}
				<Field label="Pemasok (opsional)" id="asset-supplier">
					<Select id="asset-supplier" bind:value={form.supplier_id}>
						<option value="">Tidak dicatat</option>
						{#each suppliers as s (s.id)}<option value={s.id}>{s.name}</option>{/each}
					</Select>
				</Field>
			{/if}
			<Field label="Tanggal perolehan" id="asset-acquired">
				<Input id="asset-acquired" type="date" bind:value={form.acquired_on} />
			</Field>
			<Field label="Harga perolehan (Rp)" id="asset-price">
				<Input id="asset-price" type="number" min="0" step="0.01" bind:value={form.price} />
			</Field>
			<Field label="Garansi sampai" id="asset-warranty">
				<Input id="asset-warranty" type="date" bind:value={form.warranty_until} />
			</Field>
			<Field label="Kondisi" id="asset-condition">
				<Select id="asset-condition" bind:value={form.condition}>
					{#each assetConditions as c (c)}
						<option value={c}>{t(`asset.condition.${c}`)}</option>
					{/each}
				</Select>
			</Field>
			<Field label="Pemeliharaan tiap (bulan)" id="asset-maintenance">
				<Input
					id="asset-maintenance"
					type="number"
					min="1"
					max="120"
					bind:value={form.maintenance_months}
				/>
			</Field>
			<Field label="Pemeliharaan berikutnya" id="asset-maintenance-due">
				<Input id="asset-maintenance-due" type="date" bind:value={form.maintenance_due} />
			</Field>
			<Field label="Kalibrasi tiap (bulan)" id="asset-calibration">
				<Input
					id="asset-calibration"
					type="number"
					min="1"
					max="120"
					bind:value={form.calibration_months}
				/>
			</Field>
			<Field label="Kalibrasi berikutnya" id="asset-calibration-due">
				<Input id="asset-calibration-due" type="date" bind:value={form.calibration_due} />
			</Field>
			{#if form.kind === 'instrument_set'}
				<Field label="Steril selama (hari)" id="asset-sterile">
					<Input
						id="asset-sterile"
						type="number"
						min="1"
						max="365"
						bind:value={form.sterile_days}
					/>
				</Field>
			{/if}
			{#if !asset}
				<Field label="Unit" id="asset-unit">
					<Select id="asset-unit" bind:value={form.unit_id}>
						<option value="">Belum ditempatkan</option>
						{#each units as u (u.id)}<option value={u.id}>{u.name}</option>{/each}
					</Select>
				</Field>
				<Field label="Ruang atau tempat" id="asset-place">
					<Input id="asset-place" bind:value={form.place} />
				</Field>
			{/if}
			<Field label="Catatan" id="asset-note">
				<Textarea id="asset-note" rows={2} bind:value={form.note} />
			</Field>
		</div>
		<FormActions loading={busy} oncancel={() => (open = false)} />
	</form>
</Dialog>
