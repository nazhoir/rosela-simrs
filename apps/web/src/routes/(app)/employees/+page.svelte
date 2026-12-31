<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { employeeForm, practitionerKind } from '@rosela/forms';
	import { errorText, t } from '@rosela/i18n';
	import {
		Badge,
		Button,
		Card,
		Checkbox,
		DataTable,
		Dialog,
		Field,
		Input,
		Select,
		Table
	} from '@rosela/ui';
	import { onMount } from 'svelte';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import { validate } from '#lib/forms.js';
	import { session } from '#lib/session.svelte.js';

	const facility_id = session.facilityId!;
	let items = $state<Schemas['Employee'][]>([]);
	let q = $state('');
	let form = $state({
		employee_number: '',
		full_name: '',
		profession: '',
		practitioner_kind: '',
		nik: ''
	});
	let editing = $state<Schemas['Employee'] | null>(null);
	let edit = $state({
		full_name: '',
		profession: '',
		practitioner_kind: '',
		nik: '',
		ihs_number: '',
		is_active: true
	});
	let errors = $state<Record<string, string>>({});
	let failure = $state<string | null>(null);
	let busy = $state(false);
	let adding = $state(false);

	async function load() {
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/employees', {
			params: { path: { facility_id }, query: { q: q || undefined } }
		});
		if (data) items = data.items;
		else failure = errorText(error);
	}
	onMount(load);

	function start() {
		failure = null;
		errors = {};
		form = { employee_number: '', full_name: '', profession: '', practitioner_kind: '', nik: '' };
		adding = true;
	}

	async function add(e: SubmitEvent) {
		e.preventDefault();
		failure = null;
		const v = validate(employeeForm, form);
		errors = v.errors ?? {};
		if (!v.data) return;
		busy = true;
		const { error } = await api.POST('/api/v1/facilities/{facility_id}/employees', {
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

	function startEdit(e: Schemas['Employee']) {
		failure = null;
		editing = e;
		edit = {
			full_name: e.full_name,
			profession: e.profession,
			practitioner_kind: e.practitioner_kind ?? '',
			nik: e.nik ?? '',
			ihs_number: e.ihs_number ?? '',
			is_active: e.is_active
		};
	}

	async function saveEdit(ev: SubmitEvent) {
		ev.preventDefault();
		if (!editing) return;
		failure = null;
		busy = true;
		const { error } = await api.PUT('/api/v1/facilities/{facility_id}/employees/{employee_id}', {
			params: { path: { facility_id, employee_id: editing.id } },
			body: {
				full_name: edit.full_name,
				profession: edit.profession,
				practitioner_kind: (edit.practitioner_kind || null) as Schemas['PractitionerKind'] | null,
				nik: edit.nik || null,
				ihs_number: edit.ihs_number || null,
				is_active: edit.is_active
			}
		});
		busy = false;
		if (error) failure = errorText(error);
		else {
			editing = null;
			await load();
		}
	}
</script>

<div class="flex flex-wrap items-center justify-between gap-3">
	<h1 class="text-2xl font-extrabold">{t('nav.employees')}</h1>
	{#if session.can('core.employee.manage')}
		<Button onclick={start}>Tambah pegawai</Button>
	{/if}
</div>

<Dialog bind:open={adding} title="Tambah pegawai" error={failure} onclose={() => (failure = null)}>
	<form class="grid gap-4" onsubmit={add} novalidate>
		<div class="grid gap-4 sm:grid-cols-2">
			<Field label="NIP / nomor pegawai" id="employee_number" error={errors.employee_number}>
				<Input
					id="employee_number"
					bind:value={form.employee_number}
					invalid={!!errors.employee_number}
				/>
			</Field>
			<Field label="Nama lengkap" id="full_name" error={errors.full_name}>
				<Input id="full_name" bind:value={form.full_name} invalid={!!errors.full_name} />
			</Field>
			<Field label="Profesi" id="profession" error={errors.profession}>
				<Input
					id="profession"
					bind:value={form.profession}
					placeholder="Dokter, perawat, ..."
					invalid={!!errors.profession}
				/>
			</Field>
			<Field label="Tenaga medis" id="practitioner_kind">
				<Select id="practitioner_kind" bind:value={form.practitioner_kind}>
					<option value="">Bukan tenaga medis</option>
					{#each practitionerKind.options as k (k)}<option value={k}>
							{t(`practitioner.${k}`)}
						</option>{/each}
				</Select>
			</Field>
			<Field label="NIK (untuk SATUSEHAT)" id="nik" error={errors.nik}>
				<Input id="nik" bind:value={form.nik} inputmode="numeric" invalid={!!errors.nik} />
			</Field>
		</div>
		<FormActions label={t('action.add')} loading={busy} oncancel={() => (adding = false)} />
	</form>
</Dialog>

<Dialog
	open={!!editing}
	title="Ubah pegawai {editing?.employee_number ?? ''}"
	error={failure}
	onclose={() => {
		editing = null;
		failure = null;
	}}
>
	<form class="grid gap-4" onsubmit={saveEdit}>
		<div class="grid gap-4 sm:grid-cols-2">
			<Field label="Nama lengkap" id="edit_name">
				<Input id="edit_name" bind:value={edit.full_name} />
			</Field>
			<Field label="Profesi" id="edit_profession">
				<Input id="edit_profession" bind:value={edit.profession} />
			</Field>
			<Field label="Tenaga medis" id="edit_kind">
				<Select id="edit_kind" bind:value={edit.practitioner_kind}>
					<option value="">Bukan tenaga medis</option>
					{#each practitionerKind.options as k (k)}<option value={k}>
							{t(`practitioner.${k}`)}
						</option>{/each}
				</Select>
			</Field>
			<Field label="NIK" id="edit_nik">
				<Input id="edit_nik" bind:value={edit.nik} inputmode="numeric" />
			</Field>
			<Field label="ID SATUSEHAT (IHS)" id="edit_ihs">
				<Input id="edit_ihs" bind:value={edit.ihs_number} />
			</Field>
			<label class="flex items-center gap-2 self-end pb-3 text-sm">
				<Checkbox bind:checked={edit.is_active} /> Aktif
			</label>
		</div>
		<FormActions loading={busy} oncancel={() => (editing = null)} />
	</form>
</Dialog>

<FormError message={adding || editing ? null : failure} />

<Card>
	{#snippet actions()}
		<form
			class="flex gap-2"
			onsubmit={(e) => {
				e.preventDefault();
				load();
			}}
		>
			<Input
				class="h-9 w-56"
				placeholder="Cari nama atau NIP"
				bind:value={q}
				aria-label="Cari pegawai"
			/>
			<Button type="submit" variant="outline" size="sm">{t('action.search')}</Button>
		</form>
	{/snippet}
	<DataTable columns={['NIP', 'Nama', 'Profesi', 'Tenaga medis', '']} rows={items}>
		{#snippet row(e)}
			<Table.Cell class="px-3 py-2 font-mono text-xs">{e.employee_number}</Table.Cell>
			<Table.Cell class="px-3 py-2">
				{e.full_name}{#if !e.is_active}
					<Badge>Nonaktif</Badge>{/if}
			</Table.Cell>
			<Table.Cell class="px-3 py-2">{e.profession}</Table.Cell>
			<Table.Cell class="px-3 py-2">
				{e.practitioner_kind ? t(`practitioner.${e.practitioner_kind}`) : '-'}
			</Table.Cell>
			<Table.Cell class="px-3 py-2 text-right">
				{#if session.can('core.employee.manage')}
					<Button size="sm" variant="ghost" onclick={() => startEdit(e)}>Ubah</Button>
				{/if}
			</Table.Cell>
		{/snippet}
	</DataTable>
</Card>
