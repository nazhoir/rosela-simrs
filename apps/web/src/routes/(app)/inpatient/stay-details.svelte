<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The open stay: the patient, what can be done, the discharge summary and
     the beds so far. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { formatDateTime, t } from '@rosela/i18n';
	import { Button, Card } from '@rosela/ui';
	import { resolve } from '$app/paths';
	import BpjsVisit from '#lib/components/bpjs-visit.svelte';
	import InhealthVisit from '#lib/components/inhealth-visit.svelte';
	import { sexShort } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';
	import DischargeSummary from './discharge-summary.svelte';
	import type { StayAction } from './stay.js';

	let {
		current,
		onaction
	}: {
		current: Schemas['Admission'];
		onaction: (action: StayAction) => void;
	} = $props();

	const can = {
		admit: session.can('inpatient.admission.manage'),
		discharge: session.can('inpatient.discharge.record'),
		surgery: session.can('surgery.booking.manage'),
		record: session.can('emr.record.read')
	};
</script>

<Card>
	<div class="flex flex-wrap items-start justify-between gap-3">
		<div>
			<p class="text-lg font-bold">{current.visit.patient_name}</p>
			<p class="text-sm text-muted-foreground">
				No. RM {current.visit.mrn} · {sexShort(current.visit.sex)} · {current.visit.age_years} tahun ·
				{t(`payer.${current.visit.payer}`)}
			</p>
			<p class="mt-1 text-sm">
				{current.visit.unit_name}
				{current.room_name ? `· ${current.room_name} ${current.bed_code}` : ''} · {t(
					`care_class.${current.care_class}`
				)}
				{current.entitled_class ? `(hak ${t(`care_class.${current.entitled_class}`)})` : ''}
			</p>
			<p class="text-sm">
				Masuk {formatDateTime(current.admitted_at)} · {t(`admission.origin.${current.origin}`)}
				· lama dirawat {current.length_of_stay} hari
			</p>
			<p class="text-sm">DPJP: {current.attending_name}</p>
			<p class="text-sm"><strong>Diagnosis masuk:</strong> {current.admission_diagnosis}</p>
			{#if current.admission_note}<p class="text-sm">{current.admission_note}</p>{/if}
		</div>
		<div class="grid justify-items-end gap-1.5">
			{#if can.record}
				<a
					class="text-sm font-semibold text-primary underline"
					href={resolve('/(app)/exam/[visitId]', { visitId: current.visit.id })}
				>
					Buka rekam medis
				</a>
			{/if}
			{#if session.can('emr.medication.read')}
				<a
					class="text-sm font-semibold text-primary underline"
					href={resolve('/(app)/medication/[visitId]', { visitId: current.visit.id })}
				>
					Pemberian obat
				</a>
			{/if}
			{#if current.discharge}
				<Button size="sm" variant="outline" onclick={() => window.print()}>
					Cetak resume medis
				</Button>
			{/if}
		</div>
	</div>
	{#if !current.discharge}
		<div class="mt-3 flex flex-wrap gap-2">
			{#if can.admit}
				<Button size="sm" variant="outline" onclick={() => onaction('transfer')}>
					Pindah tempat tidur
				</Button>
				<Button size="sm" variant="outline" onclick={() => onaction('attending')}>
					Ganti DPJP
				</Button>
			{/if}
			<Button
				size="sm"
				variant="outline"
				href="{resolve('/(app)/nutrition')}?visit={current.visit.id}"
			>
				Diet dan gizi
			</Button>
			{#if can.surgery}
				<Button
					size="sm"
					variant="outline"
					href="{resolve('/(app)/surgery')}?visit={current.visit.id}"
				>
					Jadwalkan operasi
				</Button>
			{/if}
			{#if can.discharge}
				<Button size="sm" onclick={() => onaction('discharge')}>Pulangkan</Button>
			{/if}
		</div>
	{/if}
</Card>

{#if current.visit.payer === 'bpjs'}
	<BpjsVisit visitId={current.visit.id} inpatient />
{:else if current.visit}
	<InhealthVisit visitId={current.visit.id} />
{/if}

{#if current.discharge}
	<DischargeSummary discharge={current.discharge} />
{/if}

<Card title="Riwayat tempat tidur">
	<ul class="grid gap-1 text-sm">
		{#each current.stays as s (s.id)}
			<li>
				<strong>{s.unit_name} · {s.room_name} {s.bed_code}</strong> · {t(
					`care_class.${s.care_class}`
				)}
				<span class="block text-xs text-muted-foreground">
					{formatDateTime(s.started_at)} sampai {s.ended_at
						? formatDateTime(s.ended_at)
						: 'sekarang'}
					· {s.moved_by_name}{s.reason ? ` · ${s.reason}` : ''}
				</span>
			</li>
		{/each}
	</ul>
</Card>
