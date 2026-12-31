<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The open emergency visit: the arrival, its triages and its disposition. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { formatDateTime, t } from '@rosela/i18n';
	import { Badge, Button, Card } from '@rosela/ui';
	import { resolve } from '$app/paths';
	import BpjsVisit from '#lib/components/bpjs-visit.svelte';
	import InhealthVisit from '#lib/components/inhealth-visit.svelte';
	import { sexShort } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';
	import { levelTone } from './triage.js';

	let {
		current,
		ontriage,
		ondispose
	}: {
		current: Schemas['EmergencyVisit'];
		ontriage: () => void;
		ondispose: () => void;
	} = $props();

	const can = {
		triage: session.can('emergency.triage.record'),
		dispose: session.can('emergency.disposition.record'),
		record: session.can('emr.record.read')
	};
</script>

<Card>
	<div class="flex flex-wrap items-start justify-between gap-3">
		<div>
			<p class="text-lg font-bold">{current.visit.patient_name}</p>
			<p class="text-sm text-muted-foreground">
				No. RM {current.visit.mrn} · {sexShort(current.visit.sex)} · {current.visit.age_years} tahun ·
				{current.visit.queue_code}
			</p>
			<p class="mt-1 text-sm">
				{t(`emergency.mode.${current.arrival_mode}`)} · {t(`emergency.case.${current.case_kind}`)} · datang
				{formatDateTime(current.arrived_at)}
			</p>
			{#if current.referred_from}
				<p class="text-sm">Rujukan dari {current.referred_from}</p>
			{/if}
			{#if current.brought_by}
				<p class="text-sm">Diantar oleh {current.brought_by}</p>
			{/if}
			<p class="mt-1 text-sm"><strong>Keluhan:</strong> {current.chief_complaint}</p>
			{#if current.visit.practitioner_name}
				<p class="text-sm">Dokter: {current.visit.practitioner_name}</p>
			{/if}
		</div>
		<div class="grid justify-items-end gap-1.5">
			<Badge tone={levelTone(current.triage_level)}>
				{current.triage_level
					? `Triase ${current.triage_level} ${t(`emergency.triage.${current.triage_level}`)}`
					: 'Belum triase'}
			</Badge>
			{#if current.target_minutes != null && !current.disposition}
				<span class="text-xs text-muted-foreground">
					Target diperiksa dokter: {current.target_minutes === 0
						? 'segera'
						: `${current.target_minutes} menit`}
				</span>
			{/if}
			{#if can.record}
				<a
					class="text-sm font-semibold text-primary underline"
					href={resolve('/(app)/exam/[visitId]', { visitId: current.visit.id })}
				>
					Buka rekam medis
				</a>
			{/if}
			{#if current.unidentified}
				<a
					class="text-sm text-primary underline"
					href={resolve('/(app)/patients/[id]', { id: current.visit.patient_id })}
				>
					Lengkapi identitas
				</a>
			{/if}
		</div>
	</div>
</Card>

{#if current.visit.payer === 'bpjs'}
	<BpjsVisit visitId={current.visit.id} emergency />
{:else if current.visit}
	<InhealthVisit visitId={current.visit.id} />
{/if}

{#if current.disposition}
	<Card title="Disposisi">
		<p class="text-sm">
			<strong>{t(`emergency.disposition.${current.disposition}`)}</strong>
			{current.destination ? `· ${current.destination}` : ''}
		</p>
		{#if current.disposition_reason}
			<p class="text-sm">Alasan: {current.disposition_reason}</p>
		{/if}
		{#if current.time_of_death}
			<p class="text-sm">Waktu meninggal: {formatDateTime(current.time_of_death)}</p>
		{/if}
		{#if current.disposition_note}<p class="text-sm">{current.disposition_note}</p>{/if}
		<p class="text-xs text-muted-foreground">
			{current.disposition_by_name} · {formatDateTime(current.disposition_at!)}
		</p>
	</Card>
{:else}
	{#if can.triage || can.dispose}
		<div class="flex flex-wrap gap-2">
			{#if can.triage}
				<Button variant={current.triage_level ? 'outline' : 'default'} onclick={ontriage}>
					{current.triage_level ? 'Triase ulang' : 'Isi triase'}
				</Button>
			{/if}
			{#if can.dispose}
				<Button variant={current.triage_level ? 'default' : 'outline'} onclick={ondispose}>
					Isi disposisi
				</Button>
			{/if}
		</div>
	{/if}
{/if}

{#if current.triages.length > 0}
	<Card title="Riwayat triase">
		<ul class="grid gap-1 text-sm">
			{#each current.triages as tr (tr.id)}
				<li>
					<Badge tone={levelTone(tr.level)}>{tr.level}</Badge>
					{t(`emergency.triage.${tr.level}`)} · {formatDateTime(tr.triaged_at)} · {tr.triaged_by_name}
					{#if tr.note}<span class="block text-muted-foreground">{tr.note}</span>{/if}
				</li>
			{/each}
		</ul>
	</Card>
{/if}
