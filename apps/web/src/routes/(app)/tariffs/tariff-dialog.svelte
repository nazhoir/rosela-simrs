<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Changes a tariff: its amount, who gets which part of it, and its prices
     per payer and care class. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatRupiah, t } from '@rosela/i18n';
	import { Button, Checkbox, Dialog, Field, Input, Label, Select } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import { session } from '#lib/session.svelte.js';
	import { rupiahInput, rupiahValue } from '../cashier/money.js';

	let { onsaved }: { onsaved: () => void } = $props();

	const PARTS = [
		'doctor',
		'nurse',
		'anaesthetist',
		'referral',
		'consumables',
		'management',
		'partner'
	] as const;
	const CLASSES = [
		'vvip',
		'vip',
		'class_1',
		'class_2',
		'class_3',
		'icu',
		'iccu',
		'nicu',
		'picu',
		'hcu',
		'isolation'
	] as const;
	const CATEGORIES = [
		'non_surgical_procedure',
		'surgical_procedure',
		'consultation',
		'specialist',
		'nursing',
		'support',
		'radiology',
		'laboratory',
		'blood',
		'rehabilitation',
		'room',
		'intensive_care',
		'drug',
		'chronic_drug',
		'chemotherapy_drug',
		'medical_device',
		'consumable',
		'equipment_rental'
	] as const;
	const noShares = () =>
		Object.fromEntries(PARTS.map((p) => [p, ''])) as Record<(typeof PARTS)[number], string>;

	type Price = {
		payer: Schemas['Payer'] | '';
		care_class: Schemas['CareClass'] | '';
		amount: string;
	};
	let tariff = $state<Schemas['Tariff'] | null>(null);
	let name = $state('');
	let amount = $state('');
	let active = $state(true);
	let category = $state<Schemas['TariffCategory'] | ''>('');
	let kptl = $state('');
	let shares = $state(noShares());
	let prices = $state<Price[]>([]);
	let failure = $state<string | null>(null);
	let busy = $state(false);

	const shown = (v: string) => v.replace(/\.00$/, '').replace('.', ',');
	const rest = $derived(
		rupiahValue(amount) - PARTS.reduce((s, p) => s + rupiahValue(shares[p]), 0)
	);

	export async function start(x: Schemas['Tariff']) {
		failure = null;
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/tariffs/{tariff_id}', {
			params: { path: { facility_id: session.facilityId!, tariff_id: x.id } }
		});
		name = x.name;
		amount = shown(x.amount);
		active = x.is_active;
		category = x.claim_category ?? '';
		kptl = x.kptl_code ?? '';
		shares = noShares();
		for (const s of data?.shares ?? []) if (s.part !== 'facility') shares[s.part] = shown(s.amount);
		prices = (data?.prices ?? []).map((p) => ({
			payer: p.payer ?? '',
			care_class: p.care_class ?? '',
			amount: shown(p.amount)
		}));
		if (error) failure = errorText(error);
		tariff = x;
	}

	async function save(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const { error } = await api.PUT('/api/v1/facilities/{facility_id}/tariffs/{tariff_id}', {
			params: { path: { facility_id: session.facilityId!, tariff_id: tariff!.id } },
			body: {
				name,
				amount: rupiahInput(amount) || '0',
				is_active: active,
				claim_category: category || null,
				kptl_code: kptl.trim() || null,
				shares: PARTS.filter((p) => rupiahValue(shares[p]) > 0).map((part) => ({
					part,
					amount: rupiahInput(shares[part])
				})),
				prices: prices.map((p) => ({
					payer: p.payer || null,
					care_class: p.care_class || null,
					amount: rupiahInput(p.amount) || '0'
				}))
			}
		});
		busy = false;
		failure = error ? errorText(error) : null;
		if (error) return;
		tariff = null;
		onsaved();
	}
</script>

<Dialog
	open={!!tariff}
	title="Ubah tarif {tariff?.code ?? ''}"
	description="Tagihan yang sudah dibayar tidak berubah."
	error={failure}
	onclose={() => (tariff = null)}
>
	<form class="grid gap-4" onsubmit={save}>
		<div class="grid gap-4 sm:grid-cols-2">
			<Field label="Nama layanan" id="tariff-name">
				<Input id="tariff-name" bind:value={name} required />
			</Field>
			<Field label="Nominal (Rp)" id="tariff-amount">
				<Input id="tariff-amount" bind:value={amount} inputmode="decimal" required />
			</Field>
			<Field
				label="Kelompok tarif klaim INA-CBG"
				id="tariff-category"
				hint="Tanpa pilihan, mengikuti jenis layanannya."
			>
				<Select id="tariff-category" bind:value={category}>
					<option value="">Otomatis</option>
					{#each CATEGORIES as x (x)}
						<option value={x}>{t(`claim.tariff.${x}`)}</option>
					{/each}
				</Select>
			</Field>
			<Field
				label="Kode KPTL (opsional)"
				id="tariff-kptl"
				hint="Klasifikasi dan Kodefikasi Prosedur, Tindakan dan Layanan dari Kemenkes."
			>
				<Input id="tariff-kptl" bind:value={kptl} autocomplete="off" />
			</Field>
		</div>
		<fieldset class="grid gap-3 border-t pt-4 sm:grid-cols-2">
			<legend class="float-left mb-1 font-semibold sm:col-span-2">Bagi hasil</legend>
			<p class="clear-both text-sm text-muted-foreground sm:col-span-2">
				Isi bagian yang keluar dari nominal ini. Sisanya jasa sarana fasyankes.
			</p>
			{#each PARTS as p (p)}
				<Field label="{t(`fee.part.${p}`)} (Rp)" id="share-{p}">
					<Input id="share-{p}" bind:value={shares[p]} inputmode="decimal" />
				</Field>
			{/each}
			<p class={['self-end pb-2 text-sm', rest < 0 && 'text-destructive']}>
				{t('fee.part.facility')}
				<strong class="tabular-nums">{formatRupiah(rest.toFixed(2))}</strong>
			</p>
		</fieldset>
		<fieldset class="grid gap-3 border-t pt-4">
			<legend class="float-left mb-1 font-semibold">Harga khusus</legend>
			<p class="clear-both text-sm text-muted-foreground">
				Untuk penjamin atau kelas perawatan tertentu. Bagi hasil ikut naik atau turun sebanding.
			</p>
			{#each prices as p, i (i)}
				<div class="grid items-end gap-3 sm:grid-cols-[1fr_1fr_1fr_auto]">
					<Field label="Penjamin" id="price-payer-{i}">
						<Select id="price-payer-{i}" bind:value={p.payer}>
							<option value="">Semua</option>
							{#each ['self_pay', 'bpjs'] as x (x)}
								<option value={x}>{t(`payer.${x}`)}</option>
							{/each}
						</Select>
					</Field>
					<Field label="Kelas" id="price-class-{i}">
						<Select id="price-class-{i}" bind:value={p.care_class}>
							<option value="">Semua</option>
							{#each CLASSES as x (x)}
								<option value={x}>{t(`care_class.${x}`)}</option>
							{/each}
						</Select>
					</Field>
					<Field label="Harga (Rp)" id="price-amount-{i}">
						<Input id="price-amount-{i}" bind:value={p.amount} inputmode="decimal" required />
					</Field>
					<Button variant="ghost" onclick={() => prices.splice(i, 1)}>Hapus</Button>
				</div>
			{/each}
			<div>
				<Button
					size="sm"
					variant="outline"
					onclick={() => prices.push({ payer: '', care_class: '', amount: '' })}
				>
					Tambah harga khusus
				</Button>
			</div>
		</fieldset>
		<div class="flex items-center gap-2">
			<Checkbox id="tariff-active" bind:checked={active} />
			<Label for="tariff-active">Masih dipakai</Label>
		</div>
		<FormActions loading={busy} disabled={rest < 0} oncancel={() => (tariff = null)} />
	</form>
</Dialog>
