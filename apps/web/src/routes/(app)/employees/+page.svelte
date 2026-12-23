<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { employeeForm } from '@rosela/forms';
	import { errorText, t } from '@rosela/i18n';
	import { Button, Card, DataTable, Field, Input } from '@rosela/ui';
	import { onMount } from 'svelte';
	import { api } from '#lib/api.js';
	import FormError from '#lib/components/form-error.svelte';
	import { validate } from '#lib/forms.js';
	import { session } from '#lib/session.svelte.js';

	const facility_id = session.facilityId!;
	let items = $state<Schemas['Employee'][]>([]);
	let q = $state('');
	let form = $state({ employee_number: '', full_name: '', profession: '' });
	let errors = $state<Record<string, string>>({});
	let failure = $state<string | null>(null);
	let busy = $state(false);

	async function load() {
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/employees', {
			params: { path: { facility_id }, query: { q: q || undefined } }
		});
		if (data) items = data.items;
		else failure = errorText(error);
	}
	onMount(load);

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
			form = { employee_number: '', full_name: '', profession: '' };
			await load();
		}
	}
</script>

<h1 class="text-2xl font-extrabold">{t('nav.employees')}</h1>

{#if session.can('core.employee.manage')}
	<Card title="Tambah pegawai">
		<form
			class="grid gap-4 sm:grid-cols-[10rem_1fr_12rem_auto] sm:items-end"
			onsubmit={add}
			novalidate
		>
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
			<Button type="submit" loading={busy}>{t('action.add')}</Button>
		</form>
	</Card>
{/if}

<FormError message={failure} />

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
	<DataTable columns={['NIP', 'Nama', 'Profesi']} rows={items}>
		{#snippet row(e)}
			<td class="px-3 py-2 font-mono text-xs">{e.employee_number}</td>
			<td class="px-3 py-2">{e.full_name}</td>
			<td class="px-3 py-2">{e.profession}</td>
		{/snippet}
	</DataTable>
</Card>
