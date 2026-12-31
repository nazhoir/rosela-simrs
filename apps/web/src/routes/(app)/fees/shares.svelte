<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Every personal share of a period, and naming whose it is. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatRupiah, t } from '@rosela/i18n';
	import { Badge, Button, Card, DataTable, Dialog, Field, Select, Table } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import { formatDate } from '#lib/format.js';
	import { activeEmployees } from '#lib/reference.js';
	import { session } from '#lib/session.svelte.js';

	let { from, to }: { from: string; to: string } = $props();

	type Row = Schemas['Fee'];
	const facility_id = session.facilityId!;
	const canAssign = session.can('finance.fee.manage');
	let rows = $state<Row[]>([]);
	let people = $state<Schemas['Employee'][]>([]);
	let part = $state<Schemas['FeePart'] | ''>('');
	let employee = $state('');
	let only = $state<'' | 'unpaid' | 'nameless'>('');
	let naming = $state<Row | null>(null);
	let chosen = $state('');
	let failure = $state<string | null>(null);
	let busy = $state(false);

	const total = $derived(rows.reduce((s, r) => s + Number(r.amount), 0));

	async function load() {
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/fees', {
			params: {
				path: { facility_id },
				query: {
					from,
					to,
					part: part || undefined,
					employee_id: employee || undefined,
					unpaid: only === 'unpaid',
					nameless: only === 'nameless'
				}
			}
		});
		rows = data?.items ?? [];
		failure = data ? null : errorText(error);
	}
	$effect(() => {
		void [from, to, part, employee, only];
		void load();
	});
	$effect(() => {
		void activeEmployees(facility_id).then((x) => (people = x));
	});

	async function assign(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const { error } = await api.PUT('/api/v1/facilities/{facility_id}/fees/{fee_id}/employee', {
			params: { path: { facility_id, fee_id: naming!.id } },
			body: { employee_id: chosen }
		});
		busy = false;
		failure = error ? errorText(error) : null;
		if (error) return;
		naming = null;
		await load();
	}
</script>

<div class="flex flex-wrap items-end gap-3">
	<Field label="Bagian" id="part">
		<Select id="part" bind:value={part}>
			<option value="">Semua</option>
			{#each ['doctor', 'nurse', 'anaesthetist', 'referral'] as p (p)}
				<option value={p}>{t(`fee.part.${p}`)}</option>
			{/each}
		</Select>
	</Field>
	<Field label="Pelaksana" id="employee">
		<Select id="employee" bind:value={employee}>
			<option value="">Semua</option>
			{#each people as p (p.id)}<option value={p.id}>{p.full_name}</option>{/each}
		</Select>
	</Field>
	<Field label="Tampilkan" id="only">
		<Select id="only" bind:value={only}>
			<option value="">Semua</option>
			<option value="unpaid">Belum dibayar</option>
			<option value="nameless">Belum ada nama</option>
		</Select>
	</Field>
</div>
{#if !naming}<FormError message={failure} />{/if}
<Card>
	<p class="mb-3 text-sm">
		Jumlah <strong class="tabular-nums">{formatRupiah(total.toFixed(2))}</strong>
	</p>
	<DataTable
		columns={['Layanan', 'Pasien', 'Pelaksana', 'Bagian', 'Nilai', '']}
		{rows}
		empty="Tidak ada jasa medis yang cocok."
	>
		{#snippet row(r)}
			<Table.Cell class="px-3 py-2">
				{r.description}
				<span class="block text-xs text-muted-foreground">
					{formatDate(r.fee_date)} · {r.invoice_number} · {r.unit_name}
				</span>
			</Table.Cell>
			<Table.Cell class="px-3 py-2">
				{r.patient_name}
				<span class="block text-xs text-muted-foreground">{r.mrn} · {t(`payer.${r.payer}`)}</span>
			</Table.Cell>
			<Table.Cell class="px-3 py-2">
				{#if r.employee_name}
					{r.employee_name}
				{:else}
					<Badge tone="danger">Belum ada nama</Badge>
				{/if}
			</Table.Cell>
			<Table.Cell class="px-3 py-2">{t(`fee.part.${r.part}`)}</Table.Cell>
			<Table.Cell class="px-3 py-2 tabular-nums">
				{formatRupiah(r.amount)}
				{#if r.payment_number}
					<span class="block text-xs text-muted-foreground">Dibayar {r.payment_number}</span>
				{:else if Number(r.amount) < 0}
					<span class="block text-xs text-muted-foreground">Tagihannya dibatalkan</span>
				{/if}
			</Table.Cell>
			<Table.Cell class="px-3 py-2 text-right">
				{#if canAssign && !r.payment_number && Number(r.amount) > 0}
					<Button
						size="sm"
						variant="outline"
						onclick={() => {
							chosen = r.employee_id ?? '';
							failure = null;
							naming = r;
						}}
					>
						{r.employee_id ? 'Ganti' : 'Tetapkan'}
					</Button>
				{/if}
			</Table.Cell>
		{/snippet}
	</DataTable>
</Card>

<Dialog
	open={!!naming}
	title="Tetapkan pelaksana"
	description={naming ? `${naming.description}, ${t(`fee.part.${naming.part}`)}` : ''}
	error={failure}
	size="sm"
	onclose={() => (naming = null)}
>
	<form class="grid gap-4" onsubmit={assign}>
		<Field label="Pelaksana" id="fee-employee">
			<Select id="fee-employee" bind:value={chosen} required>
				<option value="">Pilih pegawai</option>
				{#each people as p (p.id)}<option value={p.id}>{p.full_name}</option>{/each}
			</Select>
		</Field>
		<FormActions loading={busy} disabled={!chosen} oncancel={() => (naming = null)} />
	</form>
</Dialog>
