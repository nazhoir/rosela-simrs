<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Requests to a store for stock: ask, follow, hand over, refuse, print. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatDateTime, t } from '@rosela/i18n';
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
	import { given } from '#lib/forms.js';
	import { session } from '#lib/session.svelte.js';
	import { drugName } from './batches.js';

	let {
		stores,
		units,
		drugs,
		onsaved
	}: {
		/** The stores in use. */
		stores: Schemas['Store'][];
		units: Schemas['Unit'][];
		drugs: Schemas['Drug'][];
		onsaved: (message: string) => void;
	} = $props();

	type Status = Schemas['StockRequestStatus'];
	const statuses: Status[] = ['submitted', 'done', 'rejected', 'cancelled'];
	const tones = {
		submitted: 'primary',
		done: 'success',
		rejected: 'danger',
		cancelled: 'neutral'
	} as const;
	const facility_id = session.facilityId!;
	const canManage = session.can('pharmacy.stock.manage');
	const canAsk = session.can('pharmacy.stock.request');
	let status = $state<Status | ''>('submitted');
	let requests = $state<Schemas['StockRequest'][]>([]);
	let failure = $state<string | null>(null);
	let busy = $state(false);

	async function load() {
		const { data, error } = await api.GET(
			'/api/v1/facilities/{facility_id}/pharmacy/stock-requests',
			{ params: { path: { facility_id }, query: { status: status || undefined } } }
		);
		if (data) requests = data.items;
		else failure = errorText(error);
	}
	$effect(() => {
		void status;
		void load();
	});

	// ----- asking -----------------------------------------------------------
	type Line = { drug_id: string; quantity: string };
	const blankLine = (): Line => ({ drug_id: '', quantity: '' });
	const blank = () => ({
		store_id: '',
		/** `unit:` or `store:` and the ID. */
		target: '',
		urgent: false,
		note: '',
		items: [blankLine()]
	});
	let asking = $state(false);
	let form = $state(blank());
	async function ask(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const [kind, id] = form.target.split(':');
		const { data, error } = await api.POST(
			'/api/v1/facilities/{facility_id}/pharmacy/stock-requests',
			{
				params: { path: { facility_id } },
				body: {
					store_id: form.store_id,
					unit_id: kind === 'unit' ? id : undefined,
					to_store_id: kind === 'store' ? id : undefined,
					urgent: form.urgent,
					note: given(form.note),
					items: form.items
				}
			}
		);
		busy = false;
		if (error) {
			failure = errorText(error);
			return;
		}
		form = { ...blank(), store_id: form.store_id, target: form.target };
		asking = false;
		failure = null;
		onsaved(`Permintaan ${data.request.number} terkirim.`);
		await load();
	}

	// ----- one request --------------------------------------------------------
	let shown = $state<Schemas['StockRequestDetail'] | null>(null);
	let granted = $state<Record<string, string>>({});
	let note = $state('');
	const r = $derived(shown?.request);
	const waiting = $derived(r?.status === 'submitted');
	async function show(request_id: string) {
		failure = null;
		note = '';
		const { data, error } = await api.GET(
			'/api/v1/facilities/{facility_id}/pharmacy/stock-requests/{request_id}',
			{ params: { path: { facility_id, request_id } } }
		);
		if (!data) {
			failure = errorText(error);
			return;
		}
		// What the store has, up to what was asked.
		granted = Object.fromEntries(
			data.items.map((i) => [i.id, String(Math.min(Number(i.quantity), Number(i.available)))])
		);
		shown = data;
	}
	async function end(how: 'hand-over' | 'reject' | 'cancel') {
		if (!shown) return;
		busy = true;
		const params = { path: { facility_id, request_id: shown.request.id } };
		const base = '/api/v1/facilities/{facility_id}/pharmacy/stock-requests/{request_id}';
		const { data, error } =
			how === 'hand-over'
				? await api.POST(`${base}/hand-over` as const, {
						params,
						body: {
							note: given(note),
							items: Object.entries(granted).map(([item_id, q]) => ({
								item_id,
								granted: String(q || 0)
							}))
						}
					})
				: await api.POST(
						how === 'reject' ? (`${base}/reject` as const) : (`${base}/cancel` as const),
						{ params, body: { note: given(note) } }
					);
		busy = false;
		if (error) {
			failure = errorText(error);
			return;
		}
		failure = null;
		shown = data;
		onsaved(
			`Permintaan ${data.request.number}: ${t(`stock_request.status.${data.request.status}`)}.`
		);
		await load();
	}
</script>

<Card>
	<div class="mb-3 flex flex-wrap items-end justify-between gap-3">
		<Field label="Status" id="request-status">
			<Select id="request-status" bind:value={status}>
				<option value="">Semua</option>
				{#each statuses as s (s)}<option value={s}>{t(`stock_request.status.${s}`)}</option>{/each}
			</Select>
		</Field>
		{#if canAsk}
			<Button
				onclick={() => {
					failure = null;
					asking = true;
				}}
			>
				Minta obat atau BHP
			</Button>
		{/if}
	</div>
	{#if failure && !asking && !shown}
		<p class="mb-3 text-sm text-destructive" role="alert">{failure}</p>
	{/if}
	<DataTable
		columns={['Waktu', 'Nomor', 'Diminta dari', 'Untuk', 'Peminta', 'Baris', 'Status', '']}
		rows={requests}
		empty="Tidak ada permintaan."
	>
		{#snippet row(r)}
			<Table.Cell class="px-3 py-2 text-xs">{formatDateTime(r.requested_at)}</Table.Cell>
			<Table.Cell class="px-3 py-2 font-mono text-xs">{r.number}</Table.Cell>
			<Table.Cell class="px-3 py-2">{r.store_name}</Table.Cell>
			<Table.Cell class="px-3 py-2">{r.for_name}</Table.Cell>
			<Table.Cell class="px-3 py-2">{r.requested_by_name}</Table.Cell>
			<Table.Cell class="px-3 py-2 tabular-nums">{r.item_count}</Table.Cell>
			<Table.Cell class="px-3 py-2">
				<span class="flex flex-wrap gap-1">
					<Badge tone={tones[r.status]}>{t(`stock_request.status.${r.status}`)}</Badge>
					{#if r.urgent}<Badge tone="danger">Segera</Badge>{/if}
				</span>
			</Table.Cell>
			<Table.Cell class="px-3 py-2 text-right">
				<Button size="sm" variant="ghost" onclick={() => show(r.id)}>Buka</Button>
			</Table.Cell>
		{/snippet}
	</DataTable>
</Card>

<Dialog
	bind:open={asking}
	title="Minta obat atau BHP"
	description="Untuk stok gudang atau depo lain, atau untuk dipakai habis di unit. Obat pasien tetap lewat resep."
	size="lg"
	error={failure}
	onclose={() => (failure = null)}
>
	<form class="grid gap-4" onsubmit={ask} novalidate>
		<div class="grid gap-4 sm:grid-cols-2">
			<Field label="Minta dari" id="q-store">
				<Select id="q-store" bind:value={form.store_id}>
					<option value="" disabled>Pilih gudang</option>
					{#each stores as s (s.id)}<option value={s.id}>{s.name}</option>{/each}
				</Select>
			</Field>
			<Field label="Untuk" id="q-target">
				<Select id="q-target" bind:value={form.target}>
					<option value="" disabled>Pilih unit atau depo</option>
					<optgroup label="Dipakai unit">
						{#each units as u (u.id)}<option value="unit:{u.id}">{u.name}</option>{/each}
					</optgroup>
					<optgroup label="Menambah stok">
						{#each stores.filter((s) => s.id !== form.store_id) as s (s.id)}
							<option value="store:{s.id}">{s.name}</option>
						{/each}
					</optgroup>
				</Select>
			</Field>
		</div>
		<div class="grid gap-2">
			{#each form.items as line, i (i)}
				<div class="flex flex-wrap items-center gap-2">
					<div class="min-w-48 flex-1">
						<Select bind:value={line.drug_id} aria-label="Obat baris {i + 1}">
							<option value="" disabled>Pilih obat atau BHP</option>
							{#each drugs as d (d.id)}<option value={d.id}>{drugName(drugs, d.id)}</option>{/each}
						</Select>
					</div>
					<div class="w-28">
						<Input
							bind:value={line.quantity}
							inputmode="decimal"
							placeholder="Jumlah"
							aria-label="Jumlah baris {i + 1}"
						/>
					</div>
					{#if form.items.length > 1}
						<Button
							size="sm"
							variant="ghost"
							onclick={() => (form.items = form.items.filter((_, j) => j !== i))}
						>
							Hapus
						</Button>
					{/if}
				</div>
			{/each}
			<Button
				variant="outline"
				class="justify-self-start"
				onclick={() => (form.items = [...form.items, blankLine()])}
			>
				Tambah baris
			</Button>
		</div>
		<label class="flex min-h-11 items-center gap-2 text-sm">
			<Checkbox bind:checked={form.urgent} /> Segera
		</label>
		<Field label="Catatan" id="q-note"><Input id="q-note" bind:value={form.note} /></Field>
		<FormActions label="Kirim permintaan" loading={busy} oncancel={() => (asking = false)} />
	</form>
</Dialog>

<Dialog
	open={!!shown}
	title="Permintaan {shown?.request.number ?? ''}"
	description={shown
		? `${shown.request.for_name} meminta dari ${shown.request.store_name}, ${formatDateTime(shown.request.requested_at)}`
		: undefined}
	size="lg"
	error={failure}
	onclose={() => {
		shown = null;
		failure = null;
	}}
>
	{#if shown && r}
		<div class="grid gap-4">
			{#if r.note}<p class="text-sm">Catatan: {r.note}</p>{/if}
			{#if r.decided_at}
				<p class="text-sm">
					{t(`stock_request.status.${r.status}`)} oleh {r.decided_by_name},
					{formatDateTime(r.decided_at)}{r.document_number ? `, dokumen ${r.document_number}` : ''}.
					{r.decision_note ?? ''}
				</p>
			{/if}
			<DataTable
				columns={['Obat', 'Diminta', ...(waiting ? ['Stok tersedia'] : []), 'Diberikan']}
				rows={shown.items}
			>
				{#snippet row(i)}
					<Table.Cell class="px-3 py-2">{i.drug_name} {i.strength ?? ''}</Table.Cell>
					<Table.Cell class="px-3 py-2 tabular-nums">{Number(i.quantity)} {i.unit}</Table.Cell>
					{#if waiting}
						<Table.Cell class="px-3 py-2 tabular-nums">{Number(i.available)}</Table.Cell>
					{/if}
					<Table.Cell class="px-3 py-2 tabular-nums">
						{#if waiting && canManage}
							<Input
								bind:value={granted[i.id]}
								inputmode="decimal"
								aria-label="Diberikan untuk {i.drug_name}"
							/>
						{:else}
							{i.granted ? Number(i.granted) : '-'}
						{/if}
					</Table.Cell>
				{/snippet}
			</DataTable>
			{#if waiting && (canManage || r.mine)}
				<Field label="Catatan (wajib bila ditolak)" id="d-note">
					<Input id="d-note" bind:value={note} />
				</Field>
				<div class="flex flex-wrap justify-end gap-2">
					{#if r.mine}
						<Button variant="outline" loading={busy} onclick={() => end('cancel')}>
							Batalkan permintaan
						</Button>
					{/if}
					{#if canManage}
						<Button variant="outline" loading={busy} onclick={() => end('reject')}>Tolak</Button>
						<Button loading={busy} onclick={() => end('hand-over')}>Berikan</Button>
					{/if}
				</div>
			{/if}
		</div>
	{/if}
</Dialog>
