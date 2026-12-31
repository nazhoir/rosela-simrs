<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Today's outpatient visits per polyclinic, with cancellation. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
	import { Badge, Button, Card, DataTable, Dialog, Field, Input, Select, Table } from '@rosela/ui';
	import { onMount } from 'svelte';
	import { resolve } from '$app/paths';
	import { api } from '#lib/api.js';
	import FormError from '#lib/components/form-error.svelte';
	import { formatTime, sexShort } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';

	const facility_id = session.facilityId!;
	let units = $state<Schemas['Unit'][]>([]);
	let unitId = $state('');
	let date = $state('');
	let visits = $state<Schemas['Visit'][]>([]);
	let failure = $state<string | null>(null);
	let cancelling = $state<Schemas['Visit'] | null>(null);
	let reason = $state('');
	let busy = $state(false);

	const counts = $derived({
		all: visits.length,
		open: visits.filter((v) => ['waiting', 'ready', 'called', 'in_exam'].includes(v.status)).length,
		finished: visits.filter((v) => v.status === 'finished').length,
		cancelled: visits.filter((v) => v.status === 'cancelled').length
	});

	async function load() {
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/visits', {
			params: {
				path: { facility_id },
				query: { unit_id: unitId || undefined, date: date || undefined }
			}
		});
		if (data) visits = data.items;
		else failure = errorText(error);
	}

	onMount(async () => {
		const { data } = await api.GET('/api/v1/facilities/{facility_id}/units', {
			params: { path: { facility_id } }
		});
		units = (data?.items ?? []).filter((u) => u.kind === 'outpatient');
		await load();
	});

	function start(v: Schemas['Visit']) {
		reason = '';
		failure = null;
		cancelling = v;
	}

	async function cancel(e: SubmitEvent) {
		e.preventDefault();
		if (!cancelling) return;
		busy = true;
		const { error } = await api.POST('/api/v1/facilities/{facility_id}/visits/{visit_id}/cancel', {
			params: { path: { facility_id, visit_id: cancelling.id } },
			body: { reason }
		});
		busy = false;
		if (error) failure = errorText(error);
		else {
			failure = null;
			cancelling = null;
			reason = '';
			await load();
		}
	}

	function tone(status: string) {
		if (status === 'finished') return 'success' as const;
		if (status === 'cancelled' || status === 'skipped') return 'danger' as const;
		if (status === 'ready' || status === 'called' || status === 'in_exam')
			return 'primary' as const;
		return 'neutral' as const;
	}
</script>

<div class="flex flex-wrap items-end justify-between gap-3">
	<div class="grid gap-1">
		<p class="text-sm text-muted-foreground">Rawat jalan</p>
		<h1 class="text-3xl font-extrabold tracking-tight">{t('nav.visits')}</h1>
	</div>
	{#if session.can('visit.visit.manage')}
		<Button href={resolve('/(app)/registration')}>Daftarkan pasien</Button>
	{/if}
</div>

<div class="grid grid-cols-2 gap-3 sm:grid-cols-4">
	{#each [['Semua', counts.all], ['Dalam antrean', counts.open], ['Selesai', counts.finished], ['Batal', counts.cancelled]] as [label, n] (label)}
		<Card>
			<p class="text-sm text-muted-foreground">{label}</p>
			<p class="font-heading text-2xl font-extrabold tabular-nums">{n}</p>
		</Card>
	{/each}
</div>

<Card>
	<form
		class="mb-4 grid gap-3 sm:grid-cols-[1fr_12rem_auto] sm:items-end"
		onsubmit={(e) => {
			e.preventDefault();
			load();
		}}
	>
		<Field label="Poli" id="unit">
			<Select id="unit" bind:value={unitId}>
				<option value="">Semua poli</option>
				{#each units as u (u.id)}<option value={u.id}>{u.name}</option>{/each}
			</Select>
		</Field>
		<Field label="Tanggal" id="date" hint="Kosong berarti hari ini">
			<Input id="date" type="date" bind:value={date} />
		</Field>
		<Button type="submit" variant="outline">Tampilkan</Button>
	</form>
	<FormError message={cancelling ? null : failure} />
	<DataTable
		columns={['No.', 'Pasien', 'Poli', 'Dokter', 'Daftar', 'Status', '']}
		rows={visits}
		empty="Belum ada kunjungan."
	>
		{#snippet row(v)}
			<Table.Cell class="px-3 py-2 font-mono font-semibold">{v.queue_code}</Table.Cell>
			<Table.Cell class="px-3 py-2">
				<a
					class="font-semibold hover:underline"
					href={resolve('/(app)/patients/[id]', { id: v.patient_id })}
				>
					{v.patient_name}
				</a>
				<span class="block text-xs text-muted-foreground">
					{v.mrn} · {sexShort(v.sex)} · {v.age_years} th
				</span>
			</Table.Cell>
			<Table.Cell class="px-3 py-2">{v.unit_name}</Table.Cell>
			<Table.Cell class="px-3 py-2">{v.practitioner_name ?? '-'}</Table.Cell>
			<Table.Cell class="px-3 py-2 tabular-nums">
				{formatTime(v.registered_at)}
				<span class="block text-xs text-muted-foreground">{t(`visit.source.${v.source}`)}</span>
			</Table.Cell>
			<Table.Cell class="px-3 py-2">
				<Badge tone={tone(v.status)}>{t(`visit.status.${v.status}`)}</Badge>
			</Table.Cell>
			<Table.Cell class="px-3 py-2 text-right">
				{#if session.can('visit.visit.manage') && ['waiting', 'ready', 'called', 'skipped'].includes(v.status)}
					<Button size="sm" variant="ghost" onclick={() => start(v)}>Batalkan</Button>
				{/if}
			</Table.Cell>
		{/snippet}
	</DataTable>
</Card>

<Dialog
	open={!!cancelling}
	title="Batalkan kunjungan {cancelling?.queue_code ?? ''}"
	description={cancelling?.patient_name}
	size="sm"
	error={failure}
	onclose={() => {
		cancelling = null;
		failure = null;
	}}
>
	<form class="grid gap-4" onsubmit={cancel}>
		<Field label="Alasan pembatalan" id="reason">
			<Input id="reason" bind:value={reason} required />
		</Field>
		<div class="flex flex-wrap justify-end gap-2 border-t pt-4">
			<Button variant="outline" onclick={() => (cancelling = null)}>{t('action.back')}</Button>
			<Button type="submit" variant="destructive" loading={busy}>Batalkan kunjungan</Button>
		</div>
	</form>
</Dialog>
