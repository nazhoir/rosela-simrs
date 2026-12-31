<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- One document of the supplies: read and print it, decide on it, and
     carry it on with the next document. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatDateTime, formatRupiah, t } from '@rosela/i18n';
	import { Alert, Badge, Button, Card, Field, Input, Table } from '@rosela/ui';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { api } from '#lib/api.js';
	import FormError from '#lib/components/form-error.svelte';
	import { formatDay } from '#lib/format.js';
	import { given } from '#lib/forms.js';
	import { session } from '#lib/session.svelte.js';
	import { hasCost, next } from '#lib/supplies.js';

	const facility_id = session.facilityId!;
	const document_id = $derived(page.params.documentId!);
	let document = $state<Schemas['SupplyDocument'] | null>(null);
	let granted = $state<Record<string, string>>({});
	let note = $state('');
	let failure = $state<string | null>(null);
	let busy = $state(false);

	function took(result: { data?: Schemas['SupplyDocument']; error?: unknown }) {
		busy = false;
		failure = result.data ? null : errorText(result.error);
		if (!result.data) return;
		document = result.data;
		granted = Object.fromEntries(result.data.lines.map((l) => [l.id, String(Number(l.quantity))]));
	}
	$effect(() => {
		api
			.GET('/api/v1/facilities/{facility_id}/supplies/documents/{document_id}', {
				params: { path: { facility_id, document_id } }
			})
			.then(took);
	});

	async function decide(approve: boolean) {
		busy = true;
		took(
			await api.POST('/api/v1/facilities/{facility_id}/supplies/documents/{document_id}/decide', {
				params: { path: { facility_id, document_id } },
				body: {
					approve,
					note: given(note),
					lines: approve
						? Object.entries(granted).map(([line_id, q]) => ({
								line_id,
								approved: String(q || 0)
							}))
						: []
				}
			})
		);
	}
	async function close(cancel: boolean) {
		busy = true;
		took(
			await api.POST('/api/v1/facilities/{facility_id}/supplies/documents/{document_id}/close', {
				params: { path: { facility_id, document_id } },
				body: { cancel }
			})
		);
	}

	const deciding = $derived(
		document?.status === 'submitted' && session.can('supply.document.approve')
	);
	const canManage = session.can('supply.stock.manage');
	/** Goods another person received can be checked once. */
	const checking = $derived(
		!!document &&
			['receipt', 'grant'].includes(document.kind) &&
			!document.decided_at &&
			session.can('supply.document.approve')
	);
	async function check() {
		busy = true;
		took(
			await api.POST('/api/v1/facilities/{facility_id}/supplies/documents/{document_id}/check', {
				params: { path: { facility_id, document_id } },
				body: { note: given(note) }
			})
		);
	}
	const following = $derived(document && canManage ? next(document) : null);
	const isOpen = $derived(
		!!document && ['submitted', 'approved', 'open'].includes(document.status)
	);
	const number = (v: string | null | undefined) =>
		v === null || v === undefined ? '' : Number(v).toLocaleString('id-ID');
</script>

<FormError message={failure} />
{#if document}
	<div class="flex flex-wrap items-start justify-between gap-3">
		<div class="grid gap-1">
			<p class="hidden text-sm font-semibold print:block">
				{session.facility?.facility.name ?? ''}
			</p>
			<h1 class="text-2xl font-extrabold">{t(`supply.kind.${document.kind}`)}</h1>
			<p class="text-sm">
				<strong>{document.number}</strong> · {formatDay(document.document_date)} ·
				{t(`supply.domain.${document.domain}`)}
			</p>
			<p class="flex flex-wrap gap-2 text-sm">
				<Badge>{t(`supply.status.${document.status}`)}</Badge>
				{#if document.urgent}<Badge tone="danger">Segera</Badge>{/if}
			</p>
		</div>
		<div class="flex flex-wrap gap-2 print:hidden">
			{#if following}
				<Button
					href="{resolve(
						'/(app)/supplies/new'
					)}?domain={document.domain}&kind={following}&source={document.id}"
				>
					{t(`supply.kind.${following}`)}
				</Button>
			{:else if document.kind === 'order' && document.domain === 'pharmacy' && isOpen && canManage}
				<Button href={resolve('/(app)/stock')}>Terima di gudang farmasi</Button>
			{/if}
			{#if isOpen && canManage}
				<Button variant="outline" loading={busy} onclick={() => close(false)}>
					Tandai selesai
				</Button>
				<Button variant="outline" loading={busy} onclick={() => close(true)}>Batalkan</Button>
			{/if}
			<Button variant="outline" onclick={() => window.print()}>Cetak</Button>
		</div>
	</div>
	<Card>
		<dl class="grid gap-x-6 gap-y-2 text-sm sm:grid-cols-2">
			{#each [['Unit', document.unit_name], ['Pemasok', document.supplier_name], ['Nomor rujukan', document.reference_no], ['Dibuat oleh', `${document.created_by_name}, ${formatDateTime(document.created_at)}`], [['receipt', 'grant'].includes(document.kind) ? 'Diperiksa oleh' : 'Diputuskan oleh', document.decided_by_name && document.decided_at ? `${document.decided_by_name}, ${formatDateTime(document.decided_at)}` : null], [['receipt', 'grant'].includes(document.kind) ? 'Catatan pemeriksaan' : 'Catatan keputusan', document.decision_note], ['Catatan', document.note]].filter((r) => r[1]) as [label, value] (label)}
				<div>
					<dt class="text-muted-foreground">{label}</dt>
					<dd class="font-medium">{value}</dd>
				</div>
			{/each}
			{#if document.source_id}
				<div>
					<dt class="text-muted-foreground">Mengikuti</dt>
					<dd>
						<a
							class="text-primary underline"
							href={resolve('/(app)/supplies/[documentId]', { documentId: document.source_id })}
						>
							{document.source_number}
						</a>
					</dd>
				</div>
			{/if}
		</dl>
	</Card>
	<Card title="Barang">
		<div class="overflow-x-auto">
			<Table.Root>
				<Table.Header>
					<Table.Row class="hover:bg-transparent">
						<Table.Head>Barang</Table.Head>
						{#if document.kind === 'count'}<Table.Head>Tercatat</Table.Head>{/if}
						<Table.Head>{document.kind === 'count' ? 'Ditemukan' : 'Jumlah'}</Table.Head>
						{#if deciding || document.lines.some((l) => l.approved !== null && l.approved !== undefined)}
							<Table.Head>Disetujui</Table.Head>
						{/if}
						{#if ['request', 'proposal', 'order'].includes(document.kind)}
							<Table.Head>Terpenuhi</Table.Head>
						{/if}
						{#if Number(document.total)}
							<Table.Head>Harga satuan</Table.Head>
							<Table.Head>Nilai</Table.Head>
						{/if}
					</Table.Row>
				</Table.Header>
				<Table.Body>
					{#each document.lines as l (l.id)}
						<Table.Row>
							<Table.Cell>
								<span class="font-semibold">{l.name}</span>
								<span class="block text-xs text-muted-foreground">{l.code}</span>
							</Table.Cell>
							{#if document.kind === 'count'}<Table.Cell>{number(l.before)}</Table.Cell>{/if}
							<Table.Cell class="tabular-nums">{number(l.quantity)} {l.unit}</Table.Cell>
							{#if deciding}
								<Table.Cell class="w-32">
									<Input
										aria-label="Disetujui untuk {l.name}"
										type="number"
										min="0"
										step="0.01"
										bind:value={granted[l.id]}
									/>
								</Table.Cell>
							{:else if l.approved !== null && l.approved !== undefined}
								<Table.Cell class="tabular-nums">{number(l.approved)}</Table.Cell>
							{/if}
							{#if ['request', 'proposal', 'order'].includes(document.kind)}
								<Table.Cell class="tabular-nums">{number(l.fulfilled)}</Table.Cell>
							{/if}
							{#if Number(document.total)}
								<Table.Cell class="tabular-nums">{formatRupiah(l.unit_cost)}</Table.Cell>
								<Table.Cell class="tabular-nums">
									{formatRupiah(String(Number(l.approved ?? l.quantity) * Number(l.unit_cost)))}
								</Table.Cell>
							{/if}
						</Table.Row>
					{/each}
				</Table.Body>
			</Table.Root>
		</div>
		{#if hasCost(document.kind) || Number(document.total)}
			<p class="mt-3 text-right font-semibold">Total {formatRupiah(document.total)}</p>
		{/if}
	</Card>
	{#if deciding}
		<Card title="Keputusan" class="print:hidden" contentClass="grid gap-3">
			<Field label="Catatan (wajib bila ditolak)" id="note">
				<Input id="note" bind:value={note} />
			</Field>
			<div class="flex gap-2">
				<Button loading={busy} onclick={() => decide(true)}>Setujui</Button>
				<Button variant="outline" loading={busy} onclick={() => decide(false)}>Tolak</Button>
			</div>
		</Card>
	{/if}
	{#if checking}
		<Card title="Pemeriksaan penerimaan" class="print:hidden" contentClass="grid gap-3">
			<Field label="Catatan (kosongkan bila sesuai)" id="check-note">
				<Input id="check-note" bind:value={note} />
			</Field>
			<div>
				<Button loading={busy} onclick={check}>Tandai sudah diperiksa</Button>
			</div>
		</Card>
	{/if}
	{#if document.kind === 'order'}
		<div class="mt-10 hidden grid-cols-2 text-center text-sm print:grid">
			<p>Pemasok<br /><br /><br /><br />(.........................)</p>
			<p>Pemesan<br /><br /><br /><br />({document.created_by_name})</p>
		</div>
	{/if}
{:else if !failure}
	<Alert>Memuat…</Alert>
{/if}
