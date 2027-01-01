<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- What a drug sells for per kind of care and payer, the fees of the
     pharmacy and the ways to compound. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { drugKind } from '@rosela/forms';
	import { errorText, t } from '@rosela/i18n';
	import { Button, Dialog, Field, Input, Select } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import { session } from '#lib/session.svelte.js';

	let { open = $bindable() }: { open: boolean } = $props();

	const facility_id = session.facilityId!;
	const cares: Schemas['PriceCare'][] = ['outpatient', 'emergency', 'inpatient', 'sale'];
	const classes: Schemas['CareClass'][] = [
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
	];
	const bases: Schemas['PriceBasis'][] = ['list', 'cost'];
	let failure = $state<string | null>(null);
	let busy = $state(false);
	let round_to = $state('0');
	let packaging_fee = $state('0');
	let service_fee = $state('0');
	let vat_percent = $state('0');
	let rules = $state<
		{
			care: Schemas['PriceCare'] | '';
			payer: Schemas['Payer'] | '';
			care_class: Schemas['CareClass'] | '';
			drug_kind: Schemas['DrugKind'] | '';
			basis: Schemas['PriceBasis'];
			percent: string;
		}[]
	>([]);
	let methods = $state<{ name: string; unit: string; fee: string }[]>([]);
	const plain = (v: string) => String(Number(v));

	$effect(() => {
		if (!open) return;
		failure = null;
		void api
			.GET('/api/v1/facilities/{facility_id}/pharmacy/pricing', {
				params: { path: { facility_id } }
			})
			.then(({ data, error }) => {
				if (!data) {
					failure = errorText(error);
					return;
				}
				round_to = plain(data.round_to);
				packaging_fee = plain(data.packaging_fee);
				service_fee = plain(data.service_fee);
				vat_percent = plain(data.vat_percent);
				rules = data.rules.map((r) => ({
					care: r.care ?? '',
					payer: r.payer ?? '',
					care_class: r.care_class ?? '',
					drug_kind: r.drug_kind ?? '',
					basis: r.basis,
					percent: plain(r.percent)
				}));
				methods = data.methods.map((m) => ({ ...m, fee: plain(m.fee) }));
			});
	});

	async function save(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const money = (v: string) => v.trim().replace(',', '.') || '0';
		const { error } = await api.PUT('/api/v1/facilities/{facility_id}/pharmacy/pricing', {
			params: { path: { facility_id } },
			body: {
				round_to: money(round_to),
				packaging_fee: money(packaging_fee),
				service_fee: money(service_fee),
				vat_percent: money(vat_percent),
				rules: rules.map((r) => ({
					care: r.care || undefined,
					payer: r.payer || undefined,
					care_class: r.care_class || undefined,
					drug_kind: r.drug_kind || undefined,
					basis: r.basis,
					percent: money(r.percent)
				})),
				methods: methods.map((m) => ({ ...m, fee: money(m.fee) }))
			}
		});
		busy = false;
		if (error) failure = errorText(error);
		else open = false;
	}
</script>

<Dialog
	bind:open
	title="Aturan harga dan biaya"
	description="Tanpa aturan yang cocok, obat dijual seharga daftar. Aturan yang paling khusus yang dipakai."
	size="lg"
	error={failure}
>
	<form class="grid gap-5" onsubmit={save}>
		<div class="grid gap-4 sm:grid-cols-3">
			<Field label="Embalase per resep item (Rp)" id="packaging_fee">
				<Input id="packaging_fee" bind:value={packaging_fee} inputmode="decimal" />
			</Field>
			<Field label="Tuslah per resep item (Rp)" id="service_fee">
				<Input id="service_fee" bind:value={service_fee} inputmode="decimal" />
			</Field>
			<Field label="Bulatkan harga ke atas (Rp)" id="round_to" hint="0 berarti tidak dibulatkan.">
				<Input id="round_to" bind:value={round_to} inputmode="decimal" />
			</Field>
			<Field
				label="PPN dalam harga (%)"
				id="vat_percent"
				hint="Tidak menambah harga. Dipakai laporan PPN obat."
			>
				<Input id="vat_percent" bind:value={vat_percent} inputmode="decimal" />
			</Field>
		</div>

		<fieldset class="grid gap-3">
			<legend class="mb-2 font-semibold">Aturan harga jual</legend>
			{#each rules as r, n (n)}
				<div class="grid gap-2 rounded-lg border p-3 sm:grid-cols-2 lg:grid-cols-3">
					<Select bind:value={r.care} aria-label="Layanan aturan {n + 1}">
						<option value="">Semua layanan</option>
						{#each cares as c (c)}<option value={c}>{t(`price.care.${c}`)}</option>{/each}
					</Select>
					<Select bind:value={r.payer} aria-label="Cara bayar aturan {n + 1}">
						<option value="">Semua cara bayar</option>
						<option value="self_pay">{t('payer.self_pay')}</option>
						<option value="bpjs">{t('payer.bpjs')}</option>
					</Select>
					<Select bind:value={r.care_class} aria-label="Kelas aturan {n + 1}">
						<option value="">Semua kelas</option>
						{#each classes as c (c)}<option value={c}>{t(`care_class.${c}`)}</option>{/each}
					</Select>
					<Select bind:value={r.drug_kind} aria-label="Jenis barang aturan {n + 1}">
						<option value="">Semua jenis barang</option>
						{#each drugKind.options as k (k)}
							<option value={k}>{t(`drug.kind.${k}`)}</option>
						{/each}
					</Select>
					<Select bind:value={r.basis} aria-label="Dasar harga aturan {n + 1}">
						{#each bases as b (b)}<option value={b}>{t(`price.basis.${b}`)}</option>{/each}
					</Select>
					<Input
						bind:value={r.percent}
						inputmode="decimal"
						aria-label="Tambahan persen aturan {n + 1}"
					/>
					<Button size="sm" variant="ghost" onclick={() => (rules = rules.filter((x) => x !== r))}>
						Hapus
					</Button>
				</div>
			{:else}
				<p class="text-sm text-muted-foreground">Semua obat dijual seharga daftar.</p>
			{/each}
			<div>
				<Button
					size="sm"
					variant="outline"
					onclick={() =>
						rules.push({
							care: '',
							payer: '',
							care_class: '',
							drug_kind: '',
							basis: 'cost',
							percent: '25'
						})}
				>
					Tambah aturan
				</Button>
			</div>
		</fieldset>

		<fieldset class="grid gap-3">
			<legend class="mb-2 font-semibold">Metode racik</legend>
			{#each methods as m, n (n)}
				<div class="grid gap-2 rounded-lg border p-3 sm:grid-cols-[1fr_1fr_8rem_auto]">
					<Input
						bind:value={m.name}
						placeholder="Puyer"
						aria-label="Nama metode {n + 1}"
						required
					/>
					<Input
						bind:value={m.unit}
						placeholder="bungkus"
						aria-label="Satuan metode {n + 1}"
						required
					/>
					<Input bind:value={m.fee} inputmode="decimal" aria-label="Biaya metode {n + 1} (Rp)" />
					<Button
						size="sm"
						variant="ghost"
						onclick={() => (methods = methods.filter((x) => x !== m))}
					>
						Hapus
					</Button>
				</div>
			{/each}
			<div>
				<Button
					size="sm"
					variant="outline"
					onclick={() => methods.push({ name: '', unit: '', fee: '0' })}
				>
					Tambah metode
				</Button>
			</div>
		</fieldset>
		<FormActions label="Simpan aturan" loading={busy} oncancel={() => (open = false)} />
	</form>
</Dialog>
