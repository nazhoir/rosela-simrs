<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- What an inpatient stay may cost: days in a care class, doctor's visits
     and anything else from the tariff list. Nothing is saved; it is printed
     for the patient. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { formatRupiah, t } from '@rosela/i18n';
	import { Button, Card, Field, Input, Select, Table } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import Letterhead from '#lib/components/letterhead.svelte';
	import { formatDate, today } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';

	const params = { path: { facility_id: session.facilityId! } };
	let classes = $state<Schemas['ClassTariff'][]>([]);
	let tariffs = $state<Schemas['Tariff'][]>([]);
	let name = $state('');
	let care_class = $state('');
	let days = $state('3');
	let lines = $state<{ tariff_id: string; quantity: string }[]>([]);
	let picked = $state('');

	$effect(() => {
		api
			.GET('/api/v1/facilities/{facility_id}/inpatient/class-tariffs', { params })
			.then(({ data }) => (classes = data?.items ?? []));
		api
			.GET('/api/v1/facilities/{facility_id}/tariffs', { params })
			.then(({ data }) => (tariffs = data?.items.filter((x) => x.is_active) ?? []));
	});

	const count = (v: string) => Math.max(0, Number(v) || 0);
	const rows = $derived([
		...classes
			.filter((c) => c.care_class === care_class && c.amount)
			.map((c) => ({
				label: `${t(`care_class.${c.care_class}`)}: ${c.tariff_name}`,
				quantity: count(days),
				price: Number(c.amount)
			})),
		...lines.flatMap((l) => {
			const x = tariffs.find((y) => y.id === l.tariff_id);
			return x ? [{ label: x.name, quantity: count(l.quantity), price: Number(x.amount) }] : [];
		})
	]);
	const total = $derived(rows.reduce((s, r) => s + r.quantity * r.price, 0));

	function add() {
		if (!picked) return;
		lines.push({ tariff_id: picked, quantity: '1' });
		picked = '';
	}
</script>

<div class="flex flex-wrap items-end justify-between gap-3 print:hidden">
	<div>
		<h1 class="text-2xl font-extrabold">Perkiraan biaya rawat inap</h1>
		<p class="text-sm text-muted-foreground">
			Dihitung dari tarif yang berlaku hari ini. Tidak disimpan, cetak untuk pasien.
		</p>
	</div>
	<Button disabled={!rows.length} onclick={() => window.print()}>Cetak</Button>
</div>

<Card class="print:hidden">
	<div class="grid gap-4 sm:grid-cols-3">
		<Field label="Nama pasien (opsional)" id="name"><Input id="name" bind:value={name} /></Field>
		<Field label="Kelas perawatan" id="class">
			<Select id="class" bind:value={care_class}>
				<option value="">Pilih kelas</option>
				{#each classes.filter((c) => c.amount) as c (c.care_class)}
					<option value={c.care_class}>{t(`care_class.${c.care_class}`)}</option>
				{/each}
			</Select>
		</Field>
		<Field label="Lama rawat (hari)" id="days">
			<Input id="days" type="number" min="1" max="365" bind:value={days} />
		</Field>
	</div>
	<div class="mt-4 grid gap-3">
		{#each lines as l, n (n)}
			<div class="grid items-end gap-3 sm:grid-cols-[1fr_8rem_auto]">
				<p class="text-sm font-medium">{tariffs.find((x) => x.id === l.tariff_id)?.name}</p>
				<Input
					aria-label="Jumlah {tariffs.find((x) => x.id === l.tariff_id)?.name}"
					type="number"
					min="1"
					bind:value={l.quantity}
				/>
				<Button variant="ghost" onclick={() => lines.splice(n, 1)}>Hapus</Button>
			</div>
		{/each}
		<div class="flex flex-wrap items-end gap-3">
			<Field label="Tambah dari daftar tarif" id="tariff">
				<Select id="tariff" bind:value={picked}>
					<option value="">Pilih tarif</option>
					{#each tariffs as x (x.id)}
						<option value={x.id}>{x.name} ({formatRupiah(x.amount)})</option>
					{/each}
				</Select>
			</Field>
			<Button variant="outline" disabled={!picked} onclick={add}>Tambah</Button>
		</div>
	</div>
</Card>

{#if rows.length}
	<Card>
		<div class="hidden print:block"><Letterhead /></div>
		<h2 class="text-lg font-bold">Perkiraan biaya{name ? ` untuk ${name}` : ''}</h2>
		<p class="text-sm text-muted-foreground">{formatDate(today())}</p>
		<Table.Root class="mt-3">
			<Table.Header>
				<Table.Row>
					<Table.Head>Uraian</Table.Head>
					<Table.Head class="text-right">Jumlah</Table.Head>
					<Table.Head class="text-right">Tarif</Table.Head>
					<Table.Head class="text-right">Biaya</Table.Head>
				</Table.Row>
			</Table.Header>
			<Table.Body>
				{#each rows as r, n (n)}
					<Table.Row>
						<Table.Cell>{r.label}</Table.Cell>
						<Table.Cell class="text-right tabular-nums">{r.quantity}</Table.Cell>
						<Table.Cell class="text-right tabular-nums">
							{formatRupiah(r.price.toFixed(2))}
						</Table.Cell>
						<Table.Cell class="text-right tabular-nums">
							{formatRupiah((r.quantity * r.price).toFixed(2))}
						</Table.Cell>
					</Table.Row>
				{/each}
			</Table.Body>
			<Table.Footer>
				<Table.Row>
					<Table.Cell colspan={3} class="font-semibold">Perkiraan total</Table.Cell>
					<Table.Cell class="text-right font-bold tabular-nums">
						{formatRupiah(total.toFixed(2))}
					</Table.Cell>
				</Table.Row>
			</Table.Footer>
		</Table.Root>
		<p class="mt-3 text-sm text-muted-foreground">
			Ini perkiraan, bukan tagihan. Obat, pemeriksaan penunjang dan tindakan tambahan mengikuti
			keadaan pasien.
		</p>
	</Card>
{/if}
