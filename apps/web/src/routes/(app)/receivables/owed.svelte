<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The list of receivables: filter, record payments, bill several to one
     guarantor, and write down a service or a loan. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatRupiah, t } from '@rosela/i18n';
	import {
		Badge,
		Button,
		Card,
		Checkbox,
		DataTable,
		Field,
		Input,
		Select,
		Table
	} from '@rosela/ui';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { api } from '#lib/api.js';
	import { downloadCsv, toCsv } from '#lib/browser.js';
	import FormError from '#lib/components/form-error.svelte';
	import { formatDate, today } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';
	import NewReceivable from './new-receivable.svelte';
	import ReceivableDialog from './receivable-dialog.svelte';

	type Row = Schemas['Receivable'];
	const facility_id = session.facilityId!;
	const canManage = session.can('billing.receivable.manage');
	let rows = $state<Row[]>([]);
	let guarantors = $state<Schemas['Guarantor'][]>([]);
	let status = $state<Schemas['ReceivableStatus'] | ''>('open');
	let kind = $state<Schemas['ReceivableKind'] | ''>('');
	let debtor = $state<Schemas['Debtor'] | ''>('');
	let guarantor_id = $state('');
	let search = $state('');
	let chosen = $state<string[]>([]);
	let failure = $state<string | null>(null);
	let busy = $state(false);
	let dialog = $state<ReturnType<typeof ReceivableDialog>>();
	let adding = $state<ReturnType<typeof NewReceivable>>();

	async function load() {
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/receivables', {
			params: {
				path: { facility_id },
				query: {
					status: status || undefined,
					kind: kind || undefined,
					debtor: debtor || undefined,
					guarantor_id: guarantor_id || undefined
				}
			}
		});
		rows = data?.items ?? [];
		chosen = [];
		failure = data ? null : errorText(error);
	}
	$effect(() => {
		void [status, kind, debtor, guarantor_id];
		void load();
	});
	$effect(() => {
		api
			.GET('/api/v1/facilities/{facility_id}/guarantors', { params: { path: { facility_id } } })
			.then(({ data }) => (guarantors = data?.items ?? []));
	});

	const shown = $derived(
		rows.filter((r) =>
			[r.number, r.debtor_name, r.patient_name, r.mrn, r.invoice_number, r.description, r.category]
				.join(' ')
				.toLowerCase()
				.includes(search.trim().toLowerCase())
		)
	);
	const outstanding = $derived(shown.reduce((s, r) => s + Number(r.outstanding), 0));
	const billable = (r: Row) =>
		canManage &&
		r.status === 'open' &&
		!r.collection_id &&
		(r.debtor === 'guarantor' || r.debtor === 'bpjs');
	const first = $derived(rows.find((r) => r.id === chosen[0]));
	const sameDebtor = (r: Row) =>
		!first || (r.debtor === first.debtor && r.guarantor_id === first.guarantor_id);

	async function bill() {
		busy = true;
		const { data, error } = await api.POST('/api/v1/facilities/{facility_id}/collections', {
			params: { path: { facility_id } },
			body: { guarantor_id: first?.guarantor_id ?? null, receivable_ids: chosen }
		});
		busy = false;
		if (data)
			await goto(
				resolve('/(app)/receivables/collections/[collectionId]', {
					collectionId: data.collection.id
				})
			);
		else failure = errorText(error);
	}

	function exportCsv() {
		downloadCsv(
			'piutang.csv',
			toCsv([
				[
					'Nomor',
					'Jenis',
					'Berutang',
					'Pasien',
					'Tagihan',
					'Tanggal',
					'Jatuh tempo',
					'Nilai',
					'Terbayar',
					'Sisa',
					'Status'
				],
				...shown.map((r) => [
					r.number,
					t(`receivable.kind.${r.kind}`),
					r.debtor_name,
					r.patient_name,
					r.invoice_number,
					r.issued_on,
					r.due_on,
					r.amount,
					r.settled,
					r.outstanding,
					t(`receivable.status.${r.status}`)
				])
			])
		);
	}
</script>

<div class="flex flex-wrap items-end gap-3">
	<Field label="Cari" id="search"><Input id="search" bind:value={search} /></Field>
	<Field label="Status" id="status">
		<Select id="status" bind:value={status}>
			<option value="">Semua</option>
			{#each ['open', 'settled', 'void'] as s (s)}
				<option value={s}>{t(`receivable.status.${s}`)}</option>
			{/each}
		</Select>
	</Field>
	<Field label="Jenis" id="kind">
		<Select id="kind" bind:value={kind}>
			<option value="">Semua</option>
			{#each ['invoice', 'service', 'loan', 'drug_sale', 'shop_sale'] as k (k)}
				<option value={k}>{t(`receivable.kind.${k}`)}</option>
			{/each}
		</Select>
	</Field>
	<Field label="Yang berutang" id="debtor">
		<Select id="debtor" bind:value={debtor}>
			<option value="">Semua</option>
			{#each ['patient', 'guarantor', 'bpjs', 'person'] as d (d)}
				<option value={d}>{t(`receivable.debtor.${d}`)}</option>
			{/each}
		</Select>
	</Field>
	{#if guarantors.length}
		<Field label="Penjamin" id="guarantor">
			<Select id="guarantor" bind:value={guarantor_id}>
				<option value="">Semua</option>
				{#each guarantors as g (g.id)}<option value={g.id}>{g.name}</option>{/each}
			</Select>
		</Field>
	{/if}
	<Button variant="outline" disabled={!shown.length} onclick={exportCsv}>Unduh CSV</Button>
	{#if canManage}<Button onclick={() => adding?.start()}>Catat piutang lain</Button>{/if}
</div>
<FormError message={failure} />

{#if chosen.length}
	<div class="flex flex-wrap items-center gap-3 rounded-lg border bg-card p-3 text-sm">
		<span>{chosen.length} piutang {first?.debtor_name} dipilih</span>
		<Button size="sm" loading={busy} onclick={bill}>Buat tagihan</Button>
	</div>
{/if}
<Card>
	<p class="mb-3 text-sm">
		Sisa piutang <strong class="tabular-nums">{formatRupiah(outstanding.toFixed(2))}</strong>
	</p>
	<DataTable
		columns={['', 'Nomor', 'Berutang', 'Jatuh tempo', 'Nilai', 'Sisa', 'Status']}
		rows={shown}
		empty="Tidak ada piutang di sini."
	>
		{#snippet row(r)}
			<Table.Cell class="px-3 py-2">
				{#if billable(r)}
					<Checkbox
						aria-label="Pilih {r.number}"
						checked={chosen.includes(r.id)}
						disabled={!sameDebtor(r)}
						onCheckedChange={(on: boolean) =>
							(chosen = on ? [...chosen, r.id] : chosen.filter((x) => x !== r.id))}
					/>
				{/if}
			</Table.Cell>
			<Table.Cell class="px-3 py-2">
				<Button variant="link" class="h-auto p-0 font-semibold" onclick={() => dialog?.start(r.id)}>
					{r.number}
				</Button>
				<span class="block text-xs text-muted-foreground">
					{r.description}{r.collection_number ? `, ditagih di ${r.collection_number}` : ''}
				</span>
			</Table.Cell>
			<Table.Cell class="px-3 py-2">
				{r.debtor_name}
				{#if r.patient_name && r.debtor !== 'patient'}
					<span class="block text-xs text-muted-foreground">{r.patient_name} · {r.mrn}</span>
				{/if}
			</Table.Cell>
			<Table.Cell class="px-3 py-2">
				<span class={{ 'text-destructive': r.status === 'open' && r.due_on < today() }}>
					{formatDate(r.due_on)}
				</span>
			</Table.Cell>
			<Table.Cell class="px-3 py-2 tabular-nums">{formatRupiah(r.amount)}</Table.Cell>
			<Table.Cell class="px-3 py-2 tabular-nums">{formatRupiah(r.outstanding)}</Table.Cell>
			<Table.Cell class="px-3 py-2">
				<Badge
					tone={r.status === 'settled' ? 'success' : r.status === 'void' ? 'neutral' : 'danger'}
				>
					{t(`receivable.status.${r.status}`)}
				</Badge>
			</Table.Cell>
		{/snippet}
	</DataTable>
</Card>

<ReceivableDialog bind:this={dialog} onsaved={load} />
<NewReceivable bind:this={adding} {guarantors} onsaved={load} />
