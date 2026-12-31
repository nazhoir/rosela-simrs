<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Changes what is kept of an employee. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
	import { Dialog, Field, Input, Select, Textarea } from '@rosela/ui';
	import { untrack } from 'svelte';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import { session } from '#lib/session.svelte.js';
	import { educations, employments, taxStatuses } from './kinds.js';

	type Profile = Schemas['EmployeeProfile'];
	let {
		employee_id,
		profile,
		units,
		onclose,
		saved
	}: {
		employee_id: string;
		profile: Profile;
		units: Schemas['Unit'][];
		onclose: () => void;
		saved: (person: Schemas['Personnel']) => void;
	} = $props();

	/** Text boxes and dates: the field, its label and the kind of box. */
	const work: [keyof Profile, string, 'text' | 'date'][] = [
		['division', 'Bidang', 'text'],
		['position', 'Jabatan', 'text'],
		['position_group', 'Kelompok jabatan', 'text'],
		['position_level', 'Jenjang jabatan', 'text'],
		['joined_on', 'Mulai bekerja', 'date'],
		['left_on', 'Berhenti', 'date'],
		['registration_no', 'Nomor STR', 'text'],
		['registration_until', 'STR berlaku sampai', 'date'],
		['licence_no', 'Nomor SIP', 'text'],
		['licence_until', 'SIP berlaku sampai', 'date'],
		['risk_group', 'Risiko kerja', 'text'],
		['emergency_group', 'Peran saat darurat', 'text']
	];
	const personal: [keyof Profile, string, 'text' | 'date'][] = [
		['birth_place', 'Tempat lahir', 'text'],
		['birth_date', 'Tanggal lahir', 'date'],
		['phone', 'Telepon', 'text'],
		['email', 'Email', 'text']
	];
	let form = $state<Record<string, string>>(
		untrack(() => Object.fromEntries(Object.entries(profile).map(([k, v]) => [k, v ?? ''])))
	);
	let failure = $state<string | null>(null);
	let busy = $state(false);

	async function save(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const body = Object.fromEntries(
			Object.entries(form).map(([k, v]) => [k, v.trim() || null])
		) as Profile;
		const { data, error } = await api.PUT(
			'/api/v1/facilities/{facility_id}/hr/personnel/{employee_id}',
			{ params: { path: { facility_id: session.facilityId!, employee_id } }, body }
		);
		busy = false;
		failure = data ? null : errorText(error);
		if (!data) return;
		saved(data);
		onclose();
	}
</script>

{#snippet boxes(fields: typeof work)}
	{#each fields as [key, label, type] (key)}
		<Field {label} id="profile-{key}">
			<Input id="profile-{key}" {type} bind:value={form[key]} />
		</Field>
	{/each}
{/snippet}

{#snippet choice(key: string, label: string, options: [string, string][])}
	<Field {label} id="profile-{key}">
		<Select id="profile-{key}" bind:value={form[key]}>
			<option value="">Belum diisi</option>
			{#each options as [value, text] (value)}<option {value}>{text}</option>{/each}
		</Select>
	</Field>
{/snippet}

<Dialog open title="Data pegawai" error={failure} size="lg" {onclose}>
	<form class="grid gap-5" onsubmit={save}>
		<fieldset class="grid gap-4 sm:grid-cols-2">
			<legend class="mb-2 font-semibold">Pekerjaan</legend>
			{@render choice(
				'unit_id',
				'Unit',
				units.map((u) => [u.id, u.name])
			)}
			{@render choice(
				'employment',
				'Status kerja',
				employments.map((v) => [v, t(`hr.employment.${v}`)])
			)}
			{@render boxes(work)}
		</fieldset>
		<fieldset class="grid gap-4 sm:grid-cols-2">
			<legend class="mb-2 font-semibold">Data diri</legend>
			{@render choice('sex', 'Jenis kelamin', [
				['male', t('sex.male')],
				['female', t('sex.female')]
			])}
			{@render choice(
				'education',
				'Pendidikan terakhir',
				educations.map((v) => [v, t(`hr.education.${v}`)])
			)}
			{@render choice(
				'tax_status',
				'Status pajak',
				taxStatuses.map((v) => [v, t(`hr.tax.${v}`)])
			)}
			{@render boxes(personal)}
		</fieldset>
		<Field label="Alamat" id="profile-address">
			<Textarea id="profile-address" rows={2} maxlength={500} bind:value={form.address} />
		</Field>
		<Field label="Catatan" id="profile-note">
			<Textarea id="profile-note" rows={2} maxlength={1000} bind:value={form.note} />
		</Field>
		<FormActions loading={busy} oncancel={onclose} />
	</form>
</Dialog>
