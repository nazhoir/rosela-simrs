<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Check-ups that a company books for its people. Who comes is registered
     on the page of the appointments, like anyone else. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
	import { Badge, Button, Card, DataTable, Field, Input, Table } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import { downloadCsv, toCsv } from '#lib/browser.js';
	import FormError from '#lib/components/form-error.svelte';
	import { formatDate, monthStart, today } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';
	import BookingDialog from './booking-dialog.svelte';

	const facility_id = session.facilityId!;
	const canManage = session.can('visit.visit.manage');
	const tones = {
		booked: 'primary',
		arrived: 'success',
		cancelled: 'neutral',
		absent: 'danger'
	} as const;
	let from = $state(monthStart());
	let to = $state(today());
	let rows = $state<Schemas['Checkup'][]>([]);
	let open = $state<Schemas['CheckupDetail'] | null>(null);
	let booking = $state<'new' | 'more' | null>(null);
	let failure = $state<string | null>(null);

	async function load() {
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/checkups', {
			params: { path: { facility_id }, query: { from, to } }
		});
		failure = error ? errorText(error) : null;
		if (data) rows = data.items;
	}
	$effect(() => void load());

	async function show(checkup_id: string) {
		const { data, error } = await api.GET(
			'/api/v1/facilities/{facility_id}/checkups/{checkup_id}',
			{ params: { path: { facility_id, checkup_id } } }
		);
		failure = error ? errorText(error) : null;
		open = data ?? null;
	}

	async function setReady(person: Schemas['CheckupPerson']) {
		const { data, error } = await api.POST(
			'/api/v1/facilities/{facility_id}/checkups/{checkup_id}/people/{appointment_id}/results',
			{
				params: {
					path: { facility_id, checkup_id: open!.checkup.id, appointment_id: person.id }
				},
				body: { ready: !person.results_at }
			}
		);
		failure = error ? errorText(error) : null;
		if (data) open = data;
		void load();
	}

	function exportCsv() {
		if (!open) return;
		const rows = [
			['Nama', 'Nomor pegawai', 'No. RM', 'Nomor HP', 'Status', 'Hasil'],
			...open.list.map((x) => [
				x.full_name,
				x.employee_no ?? '',
				x.mrn ?? '',
				x.phone ?? '',
				t(`visit.appointment.status.${x.status}`),
				x.results_at ? 'Siap' : ''
			])
		];
		downloadCsv(`${open.checkup.number}.csv`, toCsv(rows));
	}
</script>

<div class="flex flex-wrap items-end justify-between gap-3">
	<div>
		<h1 class="text-2xl font-extrabold">{t('nav.checkups')}</h1>
		<p class="text-sm text-muted-foreground">
			Satu pemesanan untuk banyak pegawai. Kedatangannya dicatat di Janji temu, tagihannya di Kasir.
		</p>
	</div>
	{#if canManage}<Button onclick={() => (booking = 'new')}>Pesan MCU</Button>{/if}
</div>
<FormError message={failure} />

<Card>
	<div class="mb-3 grid gap-3 sm:grid-cols-4">
		<Field label="Dari" id="from"><Input id="from" type="date" bind:value={from} /></Field>
		<Field label="Sampai" id="to"><Input id="to" type="date" bind:value={to} /></Field>
	</div>
	<DataTable
		columns={['Tanggal', 'Nomor', 'Perusahaan', 'Poli', 'Peserta', 'Datang', 'Hasil siap', '']}
		{rows}
		empty="Belum ada pemesanan pada tanggal ini."
	>
		{#snippet row(k)}
			<Table.Cell class="px-3 py-2">{formatDate(k.day)}</Table.Cell>
			<Table.Cell class="px-3 py-2 font-mono text-xs">{k.number}</Table.Cell>
			<Table.Cell class="px-3 py-2">
				{k.guarantor_name}
				{#if k.note}<span class="block text-xs text-muted-foreground">{k.note}</span>{/if}
			</Table.Cell>
			<Table.Cell class="px-3 py-2">{k.unit_name}</Table.Cell>
			<Table.Cell class="px-3 py-2 tabular-nums">{k.people}</Table.Cell>
			<Table.Cell class="px-3 py-2 tabular-nums">{k.arrived}</Table.Cell>
			<Table.Cell class="px-3 py-2 tabular-nums">{k.ready}</Table.Cell>
			<Table.Cell class="px-3 py-2 text-right">
				<Button size="sm" variant="ghost" onclick={() => show(k.id)}>Buka</Button>
			</Table.Cell>
		{/snippet}
	</DataTable>
</Card>

{#if open}
	<Card
		title="{open.checkup.guarantor_name}, {formatDate(open.checkup.day)}"
		description={open.checkup.note ?? undefined}
	>
		<div class="mb-3 flex flex-wrap justify-end gap-2">
			<Button variant="outline" onclick={exportCsv}>Unduh CSV</Button>
			{#if canManage && open.checkup.day >= today()}
				<Button variant="outline" onclick={() => (booking = 'more')}>Tambah peserta</Button>
			{/if}
		</div>
		<DataTable
			columns={['Nama', 'Nomor pegawai', 'Nomor HP', 'Status', 'Hasil']}
			rows={open.list}
			empty="Belum ada peserta."
		>
			{#snippet row(x)}
				<Table.Cell class="px-3 py-2">
					{x.full_name}
					<span class="block text-xs text-muted-foreground">{x.mrn ?? 'Belum terdaftar'}</span>
				</Table.Cell>
				<Table.Cell class="px-3 py-2">{x.employee_no ?? '-'}</Table.Cell>
				<Table.Cell class="px-3 py-2">{x.phone ?? '-'}</Table.Cell>
				<Table.Cell class="px-3 py-2">
					<Badge tone={tones[x.status]}>{t(`visit.appointment.status.${x.status}`)}</Badge>
				</Table.Cell>
				<Table.Cell class="px-3 py-2">
					{#if x.status === 'arrived'}
						<Badge tone={x.results_at ? 'success' : 'neutral'}>
							{x.results_at ? 'Siap' : 'Menunggu'}
						</Badge>
						{#if canManage}
							<Button size="sm" variant="ghost" onclick={() => setReady(x)}>
								{x.results_at ? 'Belum siap' : 'Hasil siap'}
							</Button>
						{/if}
					{:else}-{/if}
				</Table.Cell>
			{/snippet}
		</DataTable>
	</Card>
{/if}

{#if booking}
	<BookingDialog
		checkup={booking === 'more' ? open!.checkup : null}
		onclose={() => (booking = null)}
		onsaved={(k) => {
			booking = null;
			open = k;
			if (k.checkup.day > to) to = k.checkup.day;
			else void load();
		}}
	/>
{/if}
