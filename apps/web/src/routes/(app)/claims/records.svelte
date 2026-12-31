<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Medical records that go to BPJS with the claims: what is in one, what
     it lacks, and what BPJS said of it. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatDateTime, t } from '@rosela/i18n';
	import {
		Alert,
		Badge,
		Button,
		Card,
		Checkbox,
		DataTable,
		Dialog,
		Field,
		Input,
		Table
	} from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormError from '#lib/components/form-error.svelte';
	import { formatDate, monthStart, today } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';

	type Row = Schemas['BpjsRecord'];
	const facility_id = session.facilityId!;
	const canSend = session.can('claim.claim.submit');
	let from = $state(monthStart());
	let to = $state(today());
	let waiting = $state(true);
	let rows = $state<Row[]>([]);
	let shown = $state<Schemas['BpjsRecordPreview'] | null>(null);
	let open = $state(false);
	let failure = $state<string | null>(null);
	let busy = $state('');
	const listed = $derived(waiting ? rows.filter((r) => r.state !== 'sent') : rows);

	async function load() {
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/bpjs/records', {
			params: { path: { facility_id }, query: { from, to } }
		});
		rows = data?.items ?? [];
		failure = data ? null : errorText(error);
	}
	$effect(() => {
		void [from, to];
		void load();
	});

	async function show(r: Row) {
		busy = r.sep_id;
		const { data, error } = await api.GET(
			'/api/v1/facilities/{facility_id}/bpjs/records/{sep_id}',
			{ params: { path: { facility_id, sep_id: r.sep_id } } }
		);
		busy = '';
		failure = data ? null : errorText(error);
		if (!data) return;
		shown = data;
		open = true;
	}

	async function send() {
		if (!shown) return;
		busy = 'send';
		const { data, error } = await api.POST(
			'/api/v1/facilities/{facility_id}/bpjs/records/{sep_id}/send',
			{ params: { path: { facility_id, sep_id: shown.record.sep_id } } }
		);
		busy = '';
		if (!data) {
			failure = errorText(error);
			return;
		}
		failure = data.state === 'refused' ? `BPJS menolak: ${data.message ?? ''}` : null;
		shown = { ...shown, record: data };
		await load();
		if (data.state === 'sent') open = false;
	}

	function download() {
		if (!shown) return;
		const text = JSON.stringify(shown.document, null, 2);
		const link = document.createElement('a');
		link.href = URL.createObjectURL(new Blob([text], { type: 'application/json' }));
		link.download = `${shown.record.sep_number}.json`;
		link.click();
		URL.revokeObjectURL(link.href);
	}
</script>

<div class="flex flex-wrap items-end gap-3">
	<Field label="SEP dari" id="record-from">
		<Input id="record-from" type="date" bind:value={from} />
	</Field>
	<Field label="Sampai" id="record-to">
		<Input id="record-to" type="date" bind:value={to} />
	</Field>
	<label class="flex h-9 items-center gap-2 text-sm">
		<Checkbox bind:checked={waiting} /> Hanya yang belum terkirim
	</label>
</div>
{#if !open}<FormError message={failure} />{/if}
<Card>
	<DataTable
		columns={['SEP', 'Pasien', 'Kunjungan', 'Status', '']}
		rows={listed}
		empty="Tidak ada rekam medis yang menunggu di periode ini."
	>
		{#snippet row(r)}
			<Table.Cell class="px-3 py-2">
				<span class="font-mono text-xs">{r.sep_number}</span>
				<span class="block text-xs text-muted-foreground">{formatDate(r.sep_date)}</span>
			</Table.Cell>
			<Table.Cell class="px-3 py-2">
				{r.patient_name}
				<span class="block text-xs text-muted-foreground">{r.mrn}</span>
			</Table.Cell>
			<Table.Cell class="px-3 py-2">{r.finished ? 'Selesai' : 'Masih berjalan'}</Table.Cell>
			<Table.Cell class="px-3 py-2">
				{#if r.state}
					<Badge tone={r.state === 'sent' ? 'success' : 'danger'}>
						{t(`bpjs.sent_state.${r.state}`)}
					</Badge>
					<span class="block text-xs text-muted-foreground">
						{r.sent_at && formatDateTime(r.sent_at)}{r.message ? `, ${r.message}` : ''}
					</span>
				{:else}
					<span class="text-muted-foreground">Belum dikirim</span>
				{/if}
			</Table.Cell>
			<Table.Cell class="px-3 py-2 text-right">
				<Button
					size="sm"
					variant="outline"
					loading={busy === r.sep_id}
					aria-label="Lihat rekam medis {r.patient_name}"
					onclick={() => show(r)}
				>
					Lihat
				</Button>
			</Table.Cell>
		{/snippet}
	</DataTable>
</Card>

<Dialog
	bind:open
	title={shown ? `Rekam medis ${shown.record.patient_name}` : 'Rekam medis'}
	description={shown ? `SEP ${shown.record.sep_number}` : undefined}
	error={failure}
>
	{#if shown}
		<div class="grid gap-4 text-sm">
			{#if shown.missing.length}
				<Alert>
					<ul class="grid gap-1">
						{#each shown.missing as m (m)}<li>{t(m)}</li>{/each}
					</ul>
				</Alert>
			{/if}
			<dl class="grid gap-3">
				{#each shown.sections as s (s.title)}
					<div>
						<dt class="text-muted-foreground">{s.title}</dt>
						<dd class="break-words whitespace-pre-line">{s.text}</dd>
					</div>
				{/each}
			</dl>
			<p class="text-muted-foreground">
				Isi dokumen: {shown.parts.map((p) => `${p.count} ${p.resource}`).join(', ')}.
			</p>
			<div class="flex flex-wrap justify-end gap-2 border-t pt-4">
				<Button variant="outline" onclick={download}>Unduh JSON</Button>
				{#if canSend}
					<Button loading={busy === 'send'} disabled={!shown.record.finished} onclick={send}>
						{shown.record.state === 'sent' ? 'Kirim lagi ke BPJS' : 'Kirim ke BPJS'}
					</Button>
				{/if}
			</div>
		</div>
	{/if}
</Dialog>
