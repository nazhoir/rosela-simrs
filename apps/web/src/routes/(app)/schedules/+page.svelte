<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Practice schedules: which practitioner serves which polyclinic, on
     which weekday and hours, with an optional quota per session. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { scheduleForm } from '@rosela/forms';
	import { errorText, t } from '@rosela/i18n';
	import { Badge, Button, Card, DataTable, Field, Input, Select } from '@rosela/ui';
	import { onMount } from 'svelte';
	import { api } from '#lib/api.js';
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
		else await load();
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

<h1 class="text-2xl font-extrabold">{t('nav.schedules')}</h1>

{#if session.can('core.schedule.manage')}
	<Card
		title="Tambah jadwal"
		description="Hanya pegawai yang ditandai sebagai tenaga medis yang bisa dipilih. Kosongkan kuota bila tidak dibatasi."
	>
		<form
			class="grid gap-4 sm:grid-cols-3 lg:grid-cols-[1fr_1fr_9rem_7rem_7rem_6rem_auto] lg:items-end"
			onsubmit={add}
			novalidate
		>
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
			<Button type="submit" loading={busy}>{t('action.add')}</Button>
		</form>
	</Card>
{/if}

<FormError message={failure} />

<Card>
	<DataTable columns={['Hari', 'Poli', 'Tenaga medis', 'Jam', 'Kuota', 'Status', '']} rows={items}>
		{#snippet row(s)}
			<td class="px-3 py-2">{t(`weekday.${s.weekday}`)}</td>
			<td class="px-3 py-2">{s.unit_name}</td>
			<td class="px-3 py-2">
				{s.employee_name}
				{#if !s.employee_active}<Badge tone="danger">Pegawai nonaktif</Badge>{/if}
			</td>
			<td class="px-3 py-2 tabular-nums">{s.starts_at}–{s.ends_at}</td>
			<td class="px-3 py-2 tabular-nums">{s.quota ?? 'Tanpa batas'}</td>
			<td class="px-3 py-2">
				<Badge tone={s.is_active ? 'success' : 'neutral'}>
					{s.is_active ? 'Aktif' : 'Nonaktif'}
				</Badge>
			</td>
			<td class="px-3 py-2 text-right">
				{#if session.can('core.schedule.manage')}
					<Button size="sm" variant="ghost" onclick={() => toggle(s)}>
						{s.is_active ? 'Nonaktifkan' : 'Aktifkan'}
					</Button>
				{/if}
			</td>
		{/snippet}
	</DataTable>
</Card>
