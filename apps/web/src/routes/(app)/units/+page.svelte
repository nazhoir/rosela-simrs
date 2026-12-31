<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { unitForm, unitKind } from '@rosela/forms';
	import { errorText, t } from '@rosela/i18n';
	import { Button, Card, DataTable, Dialog, Field, Input, Select, Table } from '@rosela/ui';
	import { onMount } from 'svelte';
	import { api } from '#lib/api.js';
	import ActiveBadge from '#lib/components/active-badge.svelte';
	import FormActions from '#lib/components/form-actions.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import { validate } from '#lib/forms.js';
	import { session } from '#lib/session.svelte.js';
	import ServiceLeads from './service-leads.svelte';

	const facility_id = session.facilityId!;
	let items = $state<Schemas['Unit'][]>([]);
	let form = $state({
		code: '',
		name: '',
		kind: 'outpatient' as Schemas['UnitKind'],
		queue_prefix: ''
	});
	let errors = $state<Record<string, string>>({});
	let failure = $state<string | null>(null);
	let busy = $state(false);
	let adding = $state(false);

	async function load() {
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/units', {
			params: { path: { facility_id } }
		});
		if (data) items = data.items;
		else failure = errorText(error);
	}
	onMount(load);

	/** Units whose calls can be said out loud: those with queue numbers. */
	const QUEUED: Schemas['UnitKind'][] = ['outpatient', 'cashier', 'pharmacy', 'laboratory'];
	const callable = (u: Schemas['Unit']) => QUEUED.includes(u.kind);
	const VOICES: Schemas['CallVoice'][] = ['devices', 'workstation', 'both'];

	async function setVoice(u: Schemas['Unit'], call_voice: Schemas['CallVoice']) {
		failure = null;
		const { error } = await api.PUT('/api/v1/facilities/{facility_id}/units/{unit_id}/call-voice', {
			params: { path: { facility_id, unit_id: u.id } },
			body: { call_voice }
		});
		if (error) failure = errorText(error);
		await load();
	}

	function start() {
		failure = null;
		errors = {};
		form = { code: '', name: '', kind: form.kind, queue_prefix: '' };
		adding = true;
	}

	async function add(e: SubmitEvent) {
		e.preventDefault();
		failure = null;
		const v = validate(unitForm, form);
		errors = v.errors ?? {};
		if (!v.data) return;
		busy = true;
		const { error } = await api.POST('/api/v1/facilities/{facility_id}/units', {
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
</script>

<div class="flex flex-wrap items-center justify-between gap-3">
	<h1 class="text-2xl font-extrabold">{t('nav.units')}</h1>
	{#if session.can('core.unit.manage')}
		<Button onclick={start}>Tambah unit</Button>
	{/if}
</div>

<Dialog bind:open={adding} title="Tambah unit" error={failure} onclose={() => (failure = null)}>
	<form class="grid gap-4" onsubmit={add} novalidate>
		<div class="grid gap-4 sm:grid-cols-2">
			<Field label="Kode" id="code" error={errors.code}>
				<Input id="code" bind:value={form.code} invalid={!!errors.code} />
			</Field>
			<Field label="Nama" id="name" error={errors.name}>
				<Input id="name" bind:value={form.name} invalid={!!errors.name} />
			</Field>
			<Field label="Jenis" id="kind">
				<Select id="kind" bind:value={form.kind}>
					{#each unitKind.options as k (k)}<option value={k}>{t(`unit.kind.${k}`)}</option>{/each}
				</Select>
			</Field>
			{#if QUEUED.includes(form.kind)}
				<Field
					label="Awalan antrean"
					id="queue_prefix"
					error={errors.queue_prefix}
					hint="Misalnya PD"
				>
					<Input
						id="queue_prefix"
						bind:value={form.queue_prefix}
						maxlength={4}
						invalid={!!errors.queue_prefix}
					/>
				</Field>
			{/if}
		</div>
		<FormActions label={t('action.add')} loading={busy} oncancel={() => (adding = false)} />
	</form>
</Dialog>

<FormError message={adding ? null : failure} />

<Card>
	<p class="mb-3 max-w-2xl text-sm text-muted-foreground">{t('unit.call_voice_help')}</p>
	<DataTable
		columns={['Kode', 'Nama', 'Jenis', 'Antrean', t('unit.call_voice'), 'Status']}
		rows={items}
	>
		{#snippet row(u)}
			<Table.Cell class="px-3 py-2 font-mono text-xs">{u.code}</Table.Cell>
			<Table.Cell class="px-3 py-2">{u.name}</Table.Cell>
			<Table.Cell class="px-3 py-2">{t(`unit.kind.${u.kind}`)}</Table.Cell>
			<Table.Cell class="px-3 py-2 font-mono text-xs">
				{callable(u) ? `${u.queue_prefix ?? '(kode)'}-001` : '-'}
			</Table.Cell>
			<Table.Cell class="px-3 py-2">
				{#if !callable(u)}
					-
				{:else if session.can('core.unit.manage')}
					<Select
						aria-label={`${t('unit.call_voice')} ${u.name}`}
						value={u.call_voice}
						onchange={(e) => setVoice(u, e.currentTarget.value as Schemas['CallVoice'])}
					>
						{#each VOICES as v (v)}<option value={v}>{t(`unit.call_voice.${v}`)}</option>{/each}
					</Select>
				{:else}
					{t(`unit.call_voice.${u.call_voice}`)}
				{/if}
			</Table.Cell>
			<Table.Cell class="px-3 py-2">
				<ActiveBadge active={u.is_active} />
			</Table.Cell>
		{/snippet}
	</DataTable>
</Card>

<ServiceLeads />
