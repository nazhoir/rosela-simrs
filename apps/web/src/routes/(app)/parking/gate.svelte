<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Lets vehicles in and out. A scanner types the card and presses Enter. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatDateTime, formatRupiah, t } from '@rosela/i18n';
	import { Alert, Button, Card, DataTable, Dialog, Field, Input, Select, Table } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import { given } from '#lib/forms.js';
	import { session } from '#lib/session.svelte.js';

	type Stay = Schemas['ParkingStay'];
	const facility_id = session.facilityId!;
	let rates = $state<Schemas['ParkingRate'][]>([]);
	let rows = $state<Stay[]>([]);
	let form = $state({ plate: '', rate_id: '', card: '', note: '' });
	let code = $state('');
	let leaving = $state<Stay | null>(null);
	let last = $state<{ text: string } | null>(null);
	let failure = $state<string | null>(null);
	let busy = $state(false);

	async function load() {
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/parking/stays', {
			params: { path: { facility_id }, query: { inside: true } }
		});
		rows = data?.items ?? [];
		failure = data ? null : errorText(error);
	}
	$effect(() => {
		void load();
		api
			.GET('/api/v1/facilities/{facility_id}/parking/rates', {
				params: { path: { facility_id } }
			})
			.then(({ data }) => {
				rates = data?.items.filter((r) => r.is_active) ?? [];
				form.rate_id ||= rates[0]?.id ?? '';
			});
	});

	async function enter(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const { data, error } = await api.POST('/api/v1/facilities/{facility_id}/parking/stays', {
			params: { path: { facility_id } },
			body: {
				plate: form.plate,
				rate_id: form.rate_id,
				card: given(form.card),
				note: given(form.note)
			}
		});
		busy = false;
		failure = data ? null : errorText(error);
		if (!data) return;
		last = { text: `${data.plate} masuk dengan nomor ${data.number}.` };
		form = { plate: '', rate_id: form.rate_id, card: '', note: '' };
		await load();
	}

	/** Finds who leaves by ticket, card or plate, as it stands right now. */
	async function find(e: SubmitEvent) {
		e.preventDefault();
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/parking/stays', {
			params: { path: { facility_id }, query: { inside: true, code } }
		});
		const found = data?.items[0] ?? null;
		failure = data ? (found ? null : t('office.stay_not_found')) : errorText(error);
		leaving = found;
	}

	async function leave(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const { data, error } = await api.POST(
			'/api/v1/facilities/{facility_id}/parking/stays/{stay_id}/leave',
			{ params: { path: { facility_id, stay_id: leaving!.id } } }
		);
		busy = false;
		failure = data ? null : errorText(error);
		if (!data) return;
		last = { text: `${data.plate} keluar, ${formatRupiah(data.amount)}.` };
		leaving = null;
		code = '';
		await load();
	}
</script>

{#if !leaving}<FormError message={failure} />{/if}
{#if last}<Alert tone="success">{last.text}</Alert>{/if}
<div class="grid gap-4 lg:grid-cols-2">
	<Card title="Kendaraan masuk">
		<form class="grid gap-3 sm:grid-cols-2" onsubmit={enter}>
			<Field label="Nomor kendaraan" id="plate">
				<Input id="plate" required maxlength={20} class="uppercase" bind:value={form.plate} />
			</Field>
			<Field label="Tarif" id="rate_id">
				<Select id="rate_id" required bind:value={form.rate_id}>
					{#each rates as r (r.id)}
						<option value={r.id}>
							{r.name}, {formatRupiah(r.price)} per {t(`office.unit.${r.unit}`)}
						</option>
					{:else}
						<option value="">Isi tarif dulu</option>
					{/each}
				</Select>
			</Field>
			<Field label="Kartu (opsional)" id="card" hint="Pindai atau ketik nomornya.">
				<Input id="card" maxlength={60} bind:value={form.card} />
			</Field>
			<Field label="Catatan (opsional)" id="note">
				<Input id="note" maxlength={200} bind:value={form.note} />
			</Field>
			<div><Button type="submit" loading={busy} disabled={!form.rate_id}>Catat masuk</Button></div>
		</form>
	</Card>
	<Card title="Kendaraan keluar">
		<form class="flex flex-wrap items-end gap-3" onsubmit={find}>
			<Field label="Kartu, nomor karcis atau kendaraan" id="code">
				<Input id="code" required bind:value={code} />
			</Field>
			<Button type="submit">Cari</Button>
		</form>
	</Card>
</div>
<Card title={`Di dalam: ${rows.length} kendaraan`}>
	<DataTable
		columns={['Kendaraan', 'Karcis', 'Masuk', 'Lama', 'Biaya saat ini', '']}
		{rows}
		empty="Tidak ada kendaraan di dalam."
	>
		{#snippet row(s)}
			<Table.Cell class="px-3 py-2 font-medium">
				{s.plate}
				{#if s.note}<p class="text-xs text-muted-foreground">{s.note}</p>{/if}
			</Table.Cell>
			<Table.Cell class="px-3 py-2">
				{s.number}
				{#if s.card_number}<p class="text-xs">Kartu {s.card_number}</p>{/if}
			</Table.Cell>
			<Table.Cell class="px-3 py-2">{formatDateTime(s.entered_at)}</Table.Cell>
			<Table.Cell class="px-3 py-2">{s.units} {t(`office.unit.${s.unit}`)}</Table.Cell>
			<Table.Cell class="px-3 py-2 tabular-nums">{formatRupiah(s.amount)}</Table.Cell>
			<Table.Cell class="px-3 py-2 text-right">
				<Button size="sm" variant="outline" onclick={() => (leaving = s)}>Keluar</Button>
			</Table.Cell>
		{/snippet}
	</DataTable>
</Card>

{#if leaving}
	<Dialog
		open
		title={`${leaving.plate} keluar`}
		description={`${leaving.rate}, masuk ${formatDateTime(leaving.entered_at)}.`}
		error={failure}
		onclose={() => (leaving = null)}
	>
		<form class="grid gap-4" onsubmit={leave}>
			<p class="text-3xl font-extrabold tabular-nums">{formatRupiah(leaving.amount)}</p>
			<p class="text-sm text-muted-foreground">
				{leaving.units}
				{t(`office.unit.${leaving.unit}`)} × {formatRupiah(leaving.price)}. Dihitung ulang saat
				disimpan.
			</p>
			<FormActions label="Sudah dibayar, keluar" loading={busy} oncancel={() => (leaving = null)} />
		</form>
	</Dialog>
{/if}
