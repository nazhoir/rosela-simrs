<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Asks for a budget, line by line. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatRupiah, t } from '@rosela/i18n';
	import { Button, Dialog, Field, Input, Select, Textarea } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import { today } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';
	import { rupiahInput, rupiahValue } from '../cashier/money.js';

	let { onsaved }: { onsaved: () => void } = $props();

	const params = { path: { facility_id: session.facilityId! } };
	const line = () => ({ description: '', quantity: '1', unit: '', unit_price: '' });
	const blank = () => ({
		unit_id: '',
		urgency: 'normal' as Schemas['CostUrgency'],
		purpose: '',
		reason: '',
		needed_on: ''
	});
	let open = $state(false);
	let form = $state(blank());
	let lines = $state([line()]);
	let units = $state<Schemas['Unit'][]>([]);
	let failure = $state<string | null>(null);
	let busy = $state(false);
	const total = $derived(
		lines.reduce((s, l) => s + rupiahValue(l.quantity) * rupiahValue(l.unit_price), 0)
	);

	export async function start() {
		form = blank();
		lines = [line()];
		failure = null;
		open = true;
		const { data } = await api.GET('/api/v1/facilities/{facility_id}/units', { params });
		units = data?.items.filter((u) => u.is_active) ?? [];
	}

	async function save(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const { error } = await api.POST('/api/v1/facilities/{facility_id}/cost-requests', {
			params,
			body: {
				unit_id: form.unit_id || null,
				urgency: form.urgency,
				purpose: form.purpose,
				reason: form.reason || undefined,
				needed_on: form.needed_on || null,
				lines: lines.map((l) => ({
					description: l.description,
					quantity: rupiahInput(l.quantity),
					unit: l.unit || undefined,
					unit_price: rupiahInput(l.unit_price) || '0'
				}))
			}
		});
		busy = false;
		failure = error ? errorText(error) : null;
		if (error) return;
		open = false;
		onsaved();
	}
</script>

<Dialog bind:open title="Ajukan biaya" error={failure}>
	<form class="grid gap-4" onsubmit={save}>
		<Field label="Keperluan" id="request-purpose">
			<Input id="request-purpose" bind:value={form.purpose} required />
		</Field>
		<div class="grid gap-4 sm:grid-cols-3">
			<Field label="Unit (opsional)" id="request-unit">
				<Select id="request-unit" bind:value={form.unit_id}>
					<option value="">Pilih unit</option>
					{#each units as u (u.id)}<option value={u.id}>{u.name}</option>{/each}
				</Select>
			</Field>
			<Field label="Urgensi" id="request-urgency">
				<Select id="request-urgency" bind:value={form.urgency}>
					{#each ['normal', 'urgent', 'emergency'] as u (u)}
						<option value={u}>{t(`cost_request.urgency.${u}`)}</option>
					{/each}
				</Select>
			</Field>
			<Field label="Dibutuhkan tanggal (opsional)" id="request-day">
				<Input id="request-day" type="date" min={today()} bind:value={form.needed_on} />
			</Field>
		</div>
		{#each lines as l, i (i)}
			<fieldset
				class="grid gap-3 border-t pt-3 sm:grid-cols-[1fr_5rem_6rem_9rem_auto] sm:items-end"
			>
				<legend class="sr-only">Rincian {i + 1}</legend>
				<Field label="Rincian {i + 1}" id="line-{i}">
					<Input id="line-{i}" bind:value={l.description} required />
				</Field>
				<Field label="Jumlah {i + 1}" id="line-quantity-{i}">
					<Input id="line-quantity-{i}" bind:value={l.quantity} inputmode="decimal" required />
				</Field>
				<Field label="Satuan {i + 1}" id="line-unit-{i}">
					<Input id="line-unit-{i}" bind:value={l.unit} />
				</Field>
				<Field label="Harga satuan {i + 1}" id="line-price-{i}">
					<Input id="line-price-{i}" bind:value={l.unit_price} inputmode="decimal" required />
				</Field>
				<Button
					variant="outline"
					size="sm"
					disabled={lines.length === 1}
					aria-label="Hapus rincian {i + 1}"
					onclick={() => (lines = lines.filter((_, n) => n !== i))}
				>
					Hapus
				</Button>
			</fieldset>
		{/each}
		<div class="flex flex-wrap items-center justify-between gap-3">
			<Button variant="outline" size="sm" onclick={() => (lines = [...lines, line()])}>
				Tambah rincian
			</Button>
			<p class="font-bold tabular-nums">{formatRupiah(total.toFixed(2))}</p>
		</div>
		<Field label="Alasan atau hasil yang diharapkan (opsional)" id="request-reason">
			<Textarea id="request-reason" rows={2} bind:value={form.reason} />
		</Field>
		<FormActions label="Ajukan" loading={busy} oncancel={() => (open = false)} />
	</form>
</Dialog>
