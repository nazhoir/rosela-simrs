<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Practice schedules: which practitioner serves which polyclinic, on
     which weekday and hours, with an optional quota per session. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { scheduleForm } from '@rosela/forms';
	import { errorText, t } from '@rosela/i18n';
	import { Badge, Button, Card, DataTable, Dialog, Field, Input, Select, Table } from '@rosela/ui';
	import { onMount } from 'svelte';
	import { api } from '#lib/api.js';
	import ActiveBadge from '#lib/components/active-badge.svelte';
	import FormActions from '#lib/components/form-actions.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import { validate } from '#lib/forms.js';
	import { session } from '#lib/session.svelte.js';

	const facility_id = session.facilityId!;
	let items = $state<Schemas['Schedule'][]>([]);
	let units = $state<Schemas['Unit'][]>([]);
	let practitioners = $state<Schemas['Employee'][]>([]);
	let form = $state({
		unit_id: '',
		employee_id: '',
		weekday: '1',
		starts_at: '08:00',
		ends_at: '12:00',
		quota: ''
	});
	let errors = $state<Record<string, string>>({});
	let failure = $state<string | null>(null);
	let busy = $state(false);
	let adding = $state(false);

	async function load() {
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/schedules', {
			params: { path: { facility_id } }
		});
		if (data) items = data.items;
		else failure = errorText(error);
	}

	onMount(async () => {
		const [u, e] = await Promise.all([
			api.GET('/api/v1/facilities/{facility_id}/units', { params: { path: { facility_id } } }),
			api.GET('/api/v1/facilities/{facility_id}/employees', {
				params: { path: { facility_id }, query: { practitioners: true } }
			})
		]);
		units = (u.data?.items ?? []).filter((x) => x.kind === 'outpatient');
		practitioners = (e.data?.items ?? []).filter((x) => x.is_active);
		await load();
	});

	function start() {
		failure = null;
		errors = {};
		form.quota = '';
		adding = true;
	}

	async function add(e: SubmitEvent) {
		e.preventDefault();
		failure = null;
		const v = validate(scheduleForm, form);
		errors = v.errors ?? {};
		if (!v.data) return;
		busy = true;
		const { error } = await api.POST('/api/v1/facilities/{facility_id}/schedules', {
			params: { path: { facility_id } },
			body: v.data
		});
		busy = false;
		if (error) failure = errorText(error);
		else {
			adding = false;
			await load();
		}
	}

	async function toggle(s: Schemas['Schedule']) {
		const { error } = await api.PUT(
			'/api/v1/facilities/{facility_id}/schedules/{schedule_id}/active',
			{ params: { path: { facility_id, schedule_id: s.id } }, body: { is_active: !s.is_active } }
		);
		if (error) failure = errorText(error);
		else await load();
	}
</script>

<div class="flex flex-wrap items-center justify-between gap-3">
	<h1 class="text-2xl font-extrabold">{t('nav.schedules')}</h1>
	{#if session.can('core.schedule.manage')}
		<Button onclick={start}>Tambah jadwal</Button>
	{/if}
</div>

<Dialog
	bind:open={adding}
	error={failure}
	onclose={() => (failure = null)}
	title="Tambah jadwal"
	description="Hanya pegawai yang ditandai sebagai tenaga medis yang bisa dipilih. Kosongkan kuota bila tidak dibatasi."
>
	<form class="grid gap-4" onsubmit={add} novalidate>
		<div class="grid gap-4 sm:grid-cols-2">
			<Field label="Poli" id="unit_id" error={errors.unit_id}>
				<Select id="unit_id" bind:value={form.unit_id}>
					<option value="">Pilih poli</option>
					{#each units as u (u.id)}<option value={u.id}>{u.name}</option>{/each}
				</Select>
			</Field>
			<Field label="Tenaga medis" id="employee_id" error={errors.employee_id}>
				<Select id="employee_id" bind:value={form.employee_id}>
					<option value="">Pilih</option>
					{#each practitioners as p (p.id)}<option value={p.id}>{p.full_name}</option>{/each}
				</Select>
			</Field>
			<Field label="Hari" id="weekday">
				<Select id="weekday" bind:value={form.weekday}>
					{#each [1, 2, 3, 4, 5, 6, 7] as d (d)}<option value={String(d)}>
							{t(`weekday.${d}`)}
						</option>{/each}
				</Select>
			</Field>
			<Field label="Mulai" id="starts_at" error={errors.starts_at}>
				<Input id="starts_at" type="time" bind:value={form.starts_at} />
			</Field>
			<Field label="Selesai" id="ends_at" error={errors.ends_at}>
				<Input id="ends_at" type="time" bind:value={form.ends_at} invalid={!!errors.ends_at} />
			</Field>
			<Field label="Kuota" id="quota" error={errors.quota}>
				<Input id="quota" bind:value={form.quota} inputmode="numeric" />
			</Field>
		</div>
		<FormActions label={t('action.add')} loading={busy} oncancel={() => (adding = false)} />
	</form>
</Dialog>

<FormError message={adding ? null : failure} />

<Card>
	<DataTable columns={['Hari', 'Poli', 'Tenaga medis', 'Jam', 'Kuota', 'Status', '']} rows={items}>
		{#snippet row(s)}
			<Table.Cell class="px-3 py-2">{t(`weekday.${s.weekday}`)}</Table.Cell>
			<Table.Cell class="px-3 py-2">{s.unit_name}</Table.Cell>
			<Table.Cell class="px-3 py-2">
				{s.employee_name}
				{#if !s.employee_active}<Badge tone="danger">Pegawai nonaktif</Badge>{/if}
			</Table.Cell>
			<Table.Cell class="px-3 py-2 tabular-nums">{s.starts_at}–{s.ends_at}</Table.Cell>
			<Table.Cell class="px-3 py-2 tabular-nums">{s.quota ?? 'Tanpa batas'}</Table.Cell>
			<Table.Cell class="px-3 py-2">
				<ActiveBadge active={s.is_active} />
			</Table.Cell>
			<Table.Cell class="px-3 py-2 text-right">
				{#if session.can('core.schedule.manage')}
					<Button size="sm" variant="ghost" onclick={() => toggle(s)}>
						{s.is_active ? 'Nonaktifkan' : 'Aktifkan'}
					</Button>
				{/if}
			</Table.Cell>
		{/snippet}
	</DataTable>
</Card>
