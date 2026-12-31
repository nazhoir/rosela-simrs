<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Consultations to answer, and those answered in a period. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
	import { Card, Checkbox, Field, Input, Label, Select } from '@rosela/ui';
	import { resolve } from '$app/paths';
	import { api } from '#lib/api.js';
	import ConsultationView from '#lib/components/consultation-view.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import { monthStart, today } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';

	const facility_id = session.facilityId!;
	const statuses = ['requested', 'answered', 'cancelled'] as const;
	let items = $state<Schemas['Consultation'][]>([]);
	let status = $state<Schemas['ConsultationStatus'] | ''>('requested');
	let mine = $state(false);
	let from = $state(monthStart());
	let to = $state(today());
	let failure = $state<string | null>(null);

	async function load() {
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/consultations', {
			params: {
				path: { facility_id },
				query: { from, to, status: status || undefined, mine: mine || undefined }
			}
		});
		failure = error ? errorText(error) : null;
		if (data) items = data.items;
	}
	$effect(() => {
		void [status, mine, from, to];
		void load();
	});
</script>

<div>
	<h1 class="text-2xl font-extrabold">{t('nav.consultations')}</h1>
	<p class="text-sm text-muted-foreground">
		Yang belum dijawab selalu tampil, juga dari bulan sebelumnya. Permintaan baru dibuat di halaman
		pemeriksaan pasien.
	</p>
</div>

<FormError message={failure} />

<Card contentClass="grid gap-4">
	<div class="grid gap-3 sm:grid-cols-4 sm:items-end">
		<Field label="Status" id="status">
			<Select id="status" bind:value={status}>
				<option value="">Semua</option>
				{#each statuses as s (s)}
					<option value={s}>{t(`emr.consultation.status.${s}`)}</option>
				{/each}
			</Select>
		</Field>
		<Field label="Dari" id="from"><Input id="from" type="date" bind:value={from} /></Field>
		<Field label="Sampai" id="to"><Input id="to" type="date" bind:value={to} /></Field>
		<Label class="min-h-11 font-normal"><Checkbox bind:checked={mine} /> Untuk saya saja</Label>
	</div>
	<ul class="grid gap-4">
		{#each items as k (k.id)}
			<li class="grid gap-1.5">
				<a
					class="text-sm font-semibold text-primary underline"
					href={resolve('/(app)/exam/[visitId]', { visitId: k.visit_id })}
				>
					{k.patient_name} · {k.mrn} · {k.unit_name}
				</a>
				<ConsultationView item={k} onchange={load} />
			</li>
		{:else}
			<li class="text-sm text-muted-foreground">Tidak ada konsultasi.</li>
		{/each}
	</ul>
</Card>
