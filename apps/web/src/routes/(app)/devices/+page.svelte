<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Kiosk (APM) and queue display devices of the active facility: where
     each one stands (the units it serves) and, for a display, whether it
     shows the calls, says them, or both. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
	import {
		Badge,
		Button,
		Card,
		Checkbox,
		DataTable,
		Dialog,
		Field,
		FieldLegend,
		FieldSet,
		Input,
		Select,
		Table
	} from '@rosela/ui';
	import { onMount } from 'svelte';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import { toggle } from '#lib/forms.js';
	import { session } from '#lib/session.svelte.js';

	type Kind = Schemas['DeviceKind'];
	type Mode = Schemas['DeviceMode'];
	type Placement = { mode: Mode; unit_ids: string[] };

	/** Unit kinds each device kind can serve; the API checks the same. */
	const PLACEABLE: Record<Kind, Schemas['UnitKind'][]> = {
		kiosk: ['outpatient', 'cashier', 'pharmacy', 'laboratory'],
		queue_display: ['outpatient', 'cashier', 'pharmacy', 'laboratory'],
		attendance_station: []
	};
	const MODES: Mode[] = ['display_voice', 'voice_only', 'display_only'];

	const facility_id = session.facilityId!;
	const path = { params: { path: { facility_id } } };
	let items = $state<Schemas['Device'][]>([]);
	let units = $state<Schemas['Unit'][]>([]);
	let name = $state('');
	let kind = $state<Kind>('kiosk');
	let placement = $state<Placement>({ mode: 'display_voice', unit_ids: [] });
	let nameError = $state<string | null>(null);
	let failure = $state<string | null>(null);
	let notice = $state<string | null>(null);
	let busy = $state(false);
	let adding = $state(false);
	/** The code just made; shown once. */
	let pairing = $state<Schemas['DevicePairing'] | null>(null);
	/** The device whose units and mode are being changed. */
	let editing = $state<{ device: Schemas['Device']; placement: Placement } | null>(null);

	const choices = (k: Kind) => units.filter((u) => u.is_active && PLACEABLE[k].includes(u.kind));

	async function load() {
		const [d, u] = await Promise.all([
			api.GET('/api/v1/facilities/{facility_id}/devices', path),
			api.GET('/api/v1/facilities/{facility_id}/units', path)
		]);
		if (d.data) items = d.data.items;
		else failure = errorText(d.error);
		if (u.data) units = u.data.items;
	}
	onMount(load);

	function start() {
		failure = null;
		notice = null;
		nameError = null;
		name = '';
		placement = { mode: 'display_voice', unit_ids: [] };
		adding = true;
	}

	async function add(e: SubmitEvent) {
		e.preventDefault();
		failure = null;
		notice = null;
		nameError = name.trim() ? null : t('common.required');
		if (nameError) return;
		busy = true;
		const allowed = new Set(choices(kind).map((u) => u.id));
		const { data, error } = await api.POST('/api/v1/facilities/{facility_id}/devices', {
			...path,
			body: {
				name: name.trim(),
				kind,
				mode: kind === 'queue_display' ? placement.mode : 'display_voice',
				unit_ids: placement.unit_ids.filter((id) => allowed.has(id))
			}
		});
		busy = false;
		if (!data) {
			failure = errorText(error);
			return;
		}
		pairing = data;
		adding = false;
		await load();
	}

	function edit(d: Schemas['Device']) {
		failure = null;
		notice = null;
		editing = { device: d, placement: { mode: d.mode, unit_ids: d.units.map((u) => u.id) } };
	}

	async function save(e: SubmitEvent) {
		e.preventDefault();
		if (!editing) return;
		failure = null;
		busy = true;
		const { device, placement: p } = editing;
		const { data, error } = await api.PUT(
			'/api/v1/facilities/{facility_id}/devices/{device_id}/placement',
			{ params: { path: { facility_id, device_id: device.id } }, body: p }
		);
		busy = false;
		if (!data) {
			failure = errorText(error);
			return;
		}
		notice = t('devices.placed', { name: data.name });
		editing = null;
		await load();
	}

	async function renew(d: Schemas['Device']) {
		failure = null;
		const { data, error } = await api.POST(
			'/api/v1/facilities/{facility_id}/devices/{device_id}/pairing-code',
			{ params: { path: { facility_id, device_id: d.id } } }
		);
		if (data) pairing = data;
		else failure = errorText(error);
		await load();
	}

	async function revoke(d: Schemas['Device']) {
		if (!confirm(t('devices.confirm_revoke', { name: d.name }))) return;
		failure = null;
		const { error } = await api.DELETE('/api/v1/facilities/{facility_id}/devices/{device_id}', {
			params: { path: { facility_id, device_id: d.id } }
		});
		if (error) failure = errorText(error);
		if (pairing?.device.id === d.id) pairing = null;
		if (editing?.device.id === d.id) editing = null;
		await load();
	}

	const time = (at: string | null | undefined) =>
		at ? new Date(at).toLocaleString('id-ID', { dateStyle: 'medium', timeStyle: 'short' }) : '–';
	const tone = (status: string) =>
		status === 'paired' ? 'success' : status === 'waiting' ? 'primary' : 'neutral';
	const unitNames = (d: Schemas['Device']) =>
		d.units.length ? d.units.map((u) => u.name).join(', ') : t('devices.units_all');
</script>

{#snippet placementFields(k: Kind, p: Placement, idPrefix: string)}
	{#if k === 'queue_display'}
		<Field label={t('devices.mode')} id="{idPrefix}-mode" hint={t('devices.mode_help')}>
			<Select id="{idPrefix}-mode" bind:value={p.mode}>
				{#each MODES as m (m)}
					<option value={m}>{t(`devices.mode.${m}`)}</option>
				{/each}
			</Select>
		</Field>
	{/if}
	{#if PLACEABLE[k].length}
		<FieldSet class="grid gap-2 sm:col-span-full">
			<FieldLegend class="mb-1.5 text-sm font-medium">{t('devices.units')}</FieldLegend>
			<p class="text-sm text-muted-foreground">{t('devices.units_help')}</p>
			<div class="grid gap-2 sm:grid-cols-2 lg:grid-cols-3">
				{#each choices(k) as u (u.id)}
					<label class="flex items-center gap-2 text-sm">
						<Checkbox
							checked={p.unit_ids.includes(u.id)}
							onCheckedChange={(checked) => {
								p.unit_ids = toggle(p.unit_ids, u.id, checked);
							}}
						/>
						{u.name}
					</label>
				{/each}
			</div>
		</FieldSet>
	{/if}
{/snippet}

<div class="flex flex-wrap items-start justify-between gap-3">
	<div class="grid gap-1">
		<h1 class="text-2xl font-extrabold">{t('devices.title')}</h1>
		<p class="max-w-2xl text-muted-foreground">{t('devices.help')}</p>
	</div>
	<Button onclick={start}>{t('devices.add')}</Button>
</div>

<Dialog
	bind:open={adding}
	title={t('devices.add')}
	error={failure}
	onclose={() => (failure = null)}
>
	<form class="grid gap-4" onsubmit={add} novalidate>
		<div class="grid gap-4 sm:grid-cols-2">
			<Field label={t('devices.name')} id="name" error={nameError ?? undefined}>
				<Input id="name" bind:value={name} placeholder="APM lobi utama" invalid={!!nameError} />
			</Field>
			<Field label={t('devices.kind')} id="kind">
				<Select id="kind" bind:value={kind}>
					<option value="kiosk">{t('devices.kind.kiosk')}</option>
					<option value="queue_display">{t('devices.kind.queue_display')}</option>
					<option value="attendance_station">{t('devices.kind.attendance_station')}</option>
				</Select>
			</Field>
			{@render placementFields(kind, placement, 'new')}
		</div>
		<FormActions label={t('action.add')} loading={busy} oncancel={() => (adding = false)} />
	</form>
</Dialog>

<FormError message={adding || editing ? null : failure} />
{#if notice}<p class="text-sm text-success" role="status">{notice}</p>{/if}

{#if pairing}
	<Card
		title={t('devices.code', { name: pairing.device.name })}
		description={t('devices.code_help', { time: time(pairing.expires_at) })}
	>
		<p class="font-mono text-4xl font-bold tracking-[0.3em]" aria-live="polite">
			{pairing.pairing_code.slice(0, 4)}-{pairing.pairing_code.slice(4)}
		</p>
	</Card>
{/if}

<Dialog
	title={t('devices.placement_title', { name: editing?.device.name ?? '' })}
	open={!!editing}
	onclose={() => {
		editing = null;
		failure = null;
	}}
	error={failure}
>
	{#if editing}
		<form class="grid gap-4" onsubmit={save} novalidate>
			{@render placementFields(editing.device.kind, editing.placement, 'edit')}
			<FormActions loading={busy} oncancel={() => (editing = null)} />
		</form>
	{/if}
</Dialog>

<Card>
	<DataTable
		columns={[
			t('devices.name'),
			t('devices.kind'),
			t('devices.units'),
			'Status',
			t('devices.last_seen'),
			''
		]}
		rows={items}
		empty={t('devices.empty')}
	>
		{#snippet row(d)}
			<Table.Cell class="px-3 py-2 font-medium">{d.name}</Table.Cell>
			<Table.Cell class="px-3 py-2">
				{t(`devices.kind.${d.kind}`)}
				{#if d.kind === 'queue_display'}
					<span class="block text-xs text-muted-foreground">{t(`devices.mode.${d.mode}`)}</span>
				{/if}
			</Table.Cell>
			<Table.Cell class="px-3 py-2 text-muted-foreground">
				{PLACEABLE[d.kind].length ? unitNames(d) : '–'}
			</Table.Cell>
			<Table.Cell class="px-3 py-2">
				<Badge tone={tone(d.status)}>{t(`devices.status.${d.status}`)}</Badge>
			</Table.Cell>
			<Table.Cell class="px-3 py-2 text-muted-foreground">{time(d.last_seen_at)}</Table.Cell>
			<Table.Cell class="px-3 py-2 text-right whitespace-nowrap">
				{#if d.status !== 'revoked'}
					{#if PLACEABLE[d.kind].length}
						<Button variant="ghost" size="sm" onclick={() => edit(d)}>
							{t('devices.edit_placement')}
						</Button>
					{/if}
					<Button variant="ghost" size="sm" onclick={() => renew(d)}>
						{t('devices.new_code')}
					</Button>
					<Button variant="ghost" size="sm" onclick={() => revoke(d)}>{t('devices.revoke')}</Button>
				{/if}
			</Table.Cell>
		{/snippet}
	</DataTable>
</Card>
