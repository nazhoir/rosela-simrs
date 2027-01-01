<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Folders lent outside a visit, such as for an audit or a claim. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatDateTime } from '@rosela/i18n';
	import { Badge, Button, Card, DataTable, Dialog, Field, Input, Select, Table } from '@rosela/ui';
	import { onMount } from 'svelte';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import PatientSearch from '#lib/components/patient-search.svelte';
	import ViewSwitch from '#lib/components/view-switch.svelte';
	import { given } from '#lib/forms.js';
	import { dayOf, formatDate, monthStart, today } from '#lib/format.js';
	import { allUnits } from '#lib/reference.js';
	import { session } from '#lib/session.svelte.js';

	type Loan = Schemas['FolderLoan'];
	const facility_id = session.facilityId!;
	const manages = session.can('filing.folder.manage');
	const shows = [
		['open', 'Belum kembali'],
		['period', 'Riwayat']
	] as const;
	let show = $state<'open' | 'period'>('open');
	let from = $state(monthStart());
	let to = $state(today());
	let rows = $state<Loan[]>([]);
	let units = $state<Schemas['Unit'][]>([]);
	let lending = $state(false);
	let patient = $state<Schemas['PatientSummary'] | null>(null);
	let found = $state<Schemas['PatientSummary'][]>([]);
	let q = $state('');
	let form = $state({ borrower: '', unit_id: '', purpose: '', due_on: '' });
	let returning = $state<Loan | null>(null);
	let note = $state('');
	let failure = $state<string | null>(null);
	let busy = $state(false);

	async function load() {
		const query = show === 'open' ? {} : { from, to };
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/paper-records/loans', {
			params: { path: { facility_id }, query }
		});
		rows = data?.items ?? [];
		failure = data ? null : errorText(error);
	}
	$effect(() => {
		void load();
	});
	onMount(() => {
		allUnits(facility_id).then((all) => (units = all));
	});

	function open() {
		const due_on = dayOf(new Date(Date.now() + 2 * 86_400_000));
		form = { borrower: '', unit_id: '', purpose: '', due_on };
		patient = null;
		found = [];
		q = '';
		failure = null;
		lending = true;
	}

	async function lend(e: SubmitEvent) {
		e.preventDefault();
		if (!patient) return;
		busy = true;
		const { data, error } = await api.POST('/api/v1/facilities/{facility_id}/paper-records/loans', {
			params: { path: { facility_id } },
			body: {
				patient_id: patient.id,
				borrower: form.borrower,
				unit_id: form.unit_id || undefined,
				purpose: form.purpose,
				due_on: form.due_on
			}
		});
		busy = false;
		failure = data ? null : errorText(error);
		if (!data) return;
		lending = false;
		await load();
	}

	async function takeBack(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const { data, error } = await api.POST(
			'/api/v1/facilities/{facility_id}/paper-records/loans/{loan_id}/return',
			{ params: { path: { facility_id, loan_id: returning!.id } }, body: { note: given(note) } }
		);
		busy = false;
		failure = data ? null : errorText(error);
		if (!data) return;
		returning = null;
		await load();
	}
</script>

{#if !lending && !returning}<FormError message={failure} />{/if}
<div class="flex flex-wrap items-end justify-between gap-3">
	<div class="flex flex-wrap items-end gap-3">
		<ViewSwitch views={shows} bind:value={show} label="Peminjaman" />
		{#if show === 'period'}
			<Field label="Dipinjam dari" id="from">
				<Input id="from" type="date" required bind:value={from} />
			</Field>
			<Field label="Sampai" id="to"><Input id="to" type="date" required bind:value={to} /></Field>
		{/if}
	</div>
	{#if manages}<Button onclick={open}>Pinjamkan berkas</Button>{/if}
</div>
<Card>
	<DataTable
		columns={['Pasien', 'Peminjam', 'Keperluan', 'Dipinjam', 'Batas kembali', '']}
		{rows}
		empty="Tidak ada berkas yang dipinjam."
	>
		{#snippet row(l)}
			<Table.Cell class="px-3 py-2">
				<p class="font-medium">{l.full_name}</p>
				<p class="text-xs text-muted-foreground">{l.mrn}</p>
			</Table.Cell>
			<Table.Cell class="px-3 py-2 whitespace-normal">
				{l.borrower}
				{#if l.unit}<p class="text-xs text-muted-foreground">{l.unit}</p>{/if}
			</Table.Cell>
			<Table.Cell class="px-3 py-2 whitespace-normal">{l.purpose}</Table.Cell>
			<Table.Cell class="px-3 py-2">
				{formatDateTime(l.lent_at)}
				<p class="text-xs text-muted-foreground">{l.lent_by}</p>
			</Table.Cell>
			<Table.Cell class="px-3 py-2">
				{formatDate(l.due_on)}
				{#if l.is_late}<Badge tone="danger">Terlambat</Badge>{/if}
			</Table.Cell>
			<Table.Cell class="px-3 py-2 text-right whitespace-normal">
				{#if l.returned_at}
					Kembali {formatDateTime(l.returned_at)}
					{#if l.return_note}<p class="text-xs text-muted-foreground">{l.return_note}</p>{/if}
				{:else if manages}
					<Button
						size="sm"
						variant="outline"
						onclick={() => {
							note = '';
							failure = null;
							returning = l;
						}}
					>
						Terima kembali
					</Button>
				{/if}
			</Table.Cell>
		{/snippet}
	</DataTable>
</Card>

{#if lending}
	<Dialog open title="Pinjamkan berkas" error={failure} onclose={() => (lending = false)}>
		<form class="grid gap-4" onsubmit={lend}>
			{#if patient}
				<div class="flex items-center justify-between gap-2 text-sm">
					<p><strong>{patient.full_name}</strong> · {patient.mrn}</p>
					<Button size="sm" variant="ghost" onclick={() => (patient = null)}>Ganti</Button>
				</div>
			{:else}
				<PatientSearch
					bind:q
					bind:results={found}
					onpick={(p) => (patient = p)}
					onerror={(m) => (failure = m)}
				/>
			{/if}
			<Field label="Peminjam" id="borrower">
				<Input id="borrower" required maxlength={200} bind:value={form.borrower} />
			</Field>
			<Field label="Unit peminjam (opsional)" id="unit_id">
				<Select id="unit_id" bind:value={form.unit_id}>
					<option value="">Di luar unit</option>
					{#each units as u (u.id)}<option value={u.id}>{u.name}</option>{/each}
				</Select>
			</Field>
			<Field label="Keperluan" id="purpose">
				<Input id="purpose" required maxlength={300} bind:value={form.purpose} />
			</Field>
			<Field label="Batas kembali" id="due_on">
				<Input id="due_on" type="date" required min={today()} bind:value={form.due_on} />
			</Field>
			<FormActions
				label="Pinjamkan"
				loading={busy}
				disabled={!patient}
				oncancel={() => (lending = false)}
			/>
		</form>
	</Dialog>
{/if}
{#if returning}
	<Dialog
		open
		title="Terima berkas kembali"
		description={`${returning.full_name}, ${returning.mrn}, dari ${returning.borrower}.`}
		error={failure}
		onclose={() => (returning = null)}
	>
		<form class="grid gap-4" onsubmit={takeBack}>
			<Field label="Keadaan berkas (opsional)" id="note">
				<Input id="note" maxlength={300} bind:value={note} />
			</Field>
			<FormActions label="Terima" loading={busy} oncancel={() => (returning = null)} />
		</form>
	</Dialog>
{/if}
