<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Kiosk (APM) and queue display devices of the active facility. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
	import { Badge, Button, Card, DataTable, Field, Input, Select } from '@rosela/ui';
	import { onMount } from 'svelte';
	import { api } from '#lib/api.js';
	import FormError from '#lib/components/form-error.svelte';
	import { session } from '#lib/session.svelte.js';

	const facility_id = session.facilityId!;
	const path = { params: { path: { facility_id } } };
	let items = $state<Schemas['Device'][]>([]);
	let name = $state('');
	let kind = $state<Schemas['DeviceKind']>('kiosk');
	let nameError = $state<string | null>(null);
	let failure = $state<string | null>(null);
	let busy = $state(false);
	/** The code just made; shown once. */
	let pairing = $state<Schemas['DevicePairing'] | null>(null);

	async function load() {
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/devices', path);
		if (data) items = data.items;
		else failure = errorText(error);
	}
	onMount(load);

	async function add(e: SubmitEvent) {
		e.preventDefault();
		failure = null;
		nameError = name.trim() ? null : t('common.required');
		if (nameError) return;
		busy = true;
		const { data, error } = await api.POST('/api/v1/facilities/{facility_id}/devices', {
			...path,
			body: { name: name.trim(), kind }
		});
		busy = false;
		if (!data) {
			failure = errorText(error);
			return;
		}
		pairing = data;
		name = '';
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
		await load();
	}

	const time = (at: string | null | undefined) =>
		at ? new Date(at).toLocaleString('id-ID', { dateStyle: 'medium', timeStyle: 'short' }) : '–';
	const tone = (status: string) =>
		status === 'paired' ? 'success' : status === 'waiting' ? 'primary' : 'neutral';
</script>

<div class="grid gap-1">
	<h1 class="text-2xl font-extrabold">{t('devices.title')}</h1>
	<p class="max-w-2xl text-muted-foreground">{t('devices.help')}</p>
</div>

<Card title={t('devices.add')}>
	<form class="grid gap-4 sm:grid-cols-[1fr_16rem_auto] sm:items-end" onsubmit={add} novalidate>
		<Field label={t('devices.name')} id="name" error={nameError ?? undefined}>
			<Input id="name" bind:value={name} placeholder="APM lobi utama" invalid={!!nameError} />
		</Field>
		<Field label={t('devices.kind')} id="kind">
			<Select id="kind" bind:value={kind}>
				<option value="kiosk">{t('devices.kind.kiosk')}</option>
				<option value="queue_display">{t('devices.kind.queue_display')}</option>
			</Select>
		</Field>
		<Button type="submit" loading={busy}>{t('action.add')}</Button>
	</form>
</Card>

<FormError message={failure} />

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

<Card>
	<DataTable
		columns={[t('devices.name'), t('devices.kind'), 'Status', t('devices.last_seen'), '']}
		rows={items}
		empty={t('devices.empty')}
	>
		{#snippet row(d)}
			<td class="px-3 py-2 font-medium">{d.name}</td>
			<td class="px-3 py-2">{t(`devices.kind.${d.kind}`)}</td>
			<td class="px-3 py-2">
				<Badge tone={tone(d.status)}>{t(`devices.status.${d.status}`)}</Badge>
			</td>
			<td class="px-3 py-2 text-muted-foreground">{time(d.last_seen_at)}</td>
			<td class="px-3 py-2 text-right whitespace-nowrap">
				{#if d.status !== 'revoked'}
					<Button variant="ghost" size="sm" onclick={() => renew(d)}>
						{t('devices.new_code')}
					</Button>
					<Button variant="ghost" size="sm" onclick={() => revoke(d)}>{t('devices.revoke')}</Button>
				{/if}
			</td>
		{/snippet}
	</DataTable>
</Card>
