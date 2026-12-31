<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The medical résumé of a visit as it is printed: complaint, findings,
     diagnoses, procedures, drugs, and released laboratory and radiology
     results. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
	import { Button, Card } from '@rosela/ui';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { api } from '#lib/api.js';
	import FormError from '#lib/components/form-error.svelte';
	import Letterhead from '#lib/components/letterhead.svelte';
	import { formatDate, today } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';

	const facility_id = session.facilityId!;
	const visit_id = $derived(page.params.visitId!);
	const place = $derived(session.facility?.facility.regency);
	let rec = $state<Schemas['ClinicalRecord'] | null>(null);
	let lab = $state<Schemas['LabOrder'][]>([]);
	let radiology = $state<Schemas['RadiologyOrder'][]>([]);
	let failure = $state<string | null>(null);

	$effect(() => {
		const params = { path: { facility_id, visit_id } };
		api
			.GET('/api/v1/facilities/{facility_id}/visits/{visit_id}/record', { params })
			.then(({ data, error }) => {
				if (data) rec = data;
				else failure = errorText(error);
			});
		if (session.can('lab.order.read'))
			api
				.GET('/api/v1/facilities/{facility_id}/visits/{visit_id}/lab-orders', { params })
				.then(({ data }) => (lab = data?.items ?? []));
		if (session.can('radiology.order.read'))
			api
				.GET('/api/v1/facilities/{facility_id}/visits/{visit_id}/radiology-orders', { params })
				.then(({ data }) => (radiology = data?.items ?? []));
	});

	/** The signed notes in force, oldest first. */
	const notes = $derived(
		(rec?.notes ?? [])
			.filter((n) => n.status === 'signed' && !n.replaced_by)
			.toSorted((a, b) => a.created_at.localeCompare(b.created_at))
	);
	const told = (part: 'subjective' | 'objective' | 'assessment' | 'plan') =>
		notes
			.map((n) => n[part])
			.filter(Boolean)
			.join('\n');

	const vitals = $derived.by(() => {
		const v = rec?.vitals[0];
		if (!v) return '';
		return [
			v.systolic && v.diastolic ? `TD ${v.systolic}/${v.diastolic} mmHg` : null,
			v.pulse ? `nadi ${v.pulse}/menit` : null,
			v.respiratory_rate ? `napas ${v.respiratory_rate}/menit` : null,
			v.temperature ? `suhu ${v.temperature} °C` : null,
			v.oxygen_saturation ? `SpO2 ${v.oxygen_saturation}%` : null,
			v.weight ? `BB ${v.weight} kg` : null,
			v.height ? `TB ${v.height} cm` : null
		]
			.filter(Boolean)
			.join(', ');
	});

	const drugs = $derived.by(() => {
		const all = [rec?.prescription, ...(rec?.earlier_prescriptions ?? [])].filter(
			(p) => p && p.status !== 'draft' && p.status !== 'cancelled'
		);
		const lines = all.flatMap((p) => [
			...p!.items
				.filter((i) => !i.compound_id)
				.map((i) => `${i.drug_name}, ${i.dose}, ${i.frequency}`),
			...p!.compounds.map((k) => `${k.name}, ${k.dose}, ${k.frequency}`)
		]);
		return [...new Set(lines)].join('\n');
	});

	const labLines = $derived(
		lab
			.filter((o) => o.validated_at)
			.flatMap((o) => o.items)
			.filter((i) => i.result)
			.map(
				(i) =>
					`${i.test_name}: ${i.result!.value_numeric ?? i.result!.value_text} ${i.unit ?? ''}`.trim() +
					(i.result!.flag === 'normal' ? '' : ` (${t(`lab.flag.${i.result!.flag}`)})`)
			)
			.join('\n')
	);
	const radiologyLines = $derived(
		radiology
			.filter((o) => o.report)
			.map((o) => `${o.exam_name}: ${o.report!.impression}`)
			.join('\n')
	);

	const code = (kind: 'primary' | 'secondary') =>
		(rec?.diagnoses ?? [])
			.filter((d) => !d.removed_at && d.kind === kind)
			.map((d) => `${d.code} ${d.display}`)
			.join('\n');

	const parts = $derived(
		rec
			? [
					['Alergi', rec.allergies.map((a) => a.substance).join(', ')],
					['Keluhan dan riwayat', told('subjective')],
					['Pemeriksaan fisik', [vitals, told('objective')].filter(Boolean).join('\n')],
					['Laboratorium', labLines],
					['Radiologi', radiologyLines],
					['Penilaian', told('assessment')],
					['Diagnosis utama', code('primary')],
					['Diagnosis tambahan', code('secondary')],
					[
						'Tindakan',
						rec.procedures
							.filter((x) => !x.removed_at)
							.map((x) => `${x.code} ${x.display}`)
							.join('\n')
					],
					['Terapi', drugs],
					['Rencana dan tindak lanjut', told('plan')]
				].filter(([, text]) => text)
			: []
	);
</script>

<div class="flex flex-wrap items-end justify-between gap-3 print:hidden">
	<div class="grid gap-1">
		<a
			class="text-sm text-primary underline"
			href={resolve('/(app)/exam/[visitId]', { visitId: visit_id })}
		>
			Kembali ke pemeriksaan
		</a>
		<h1 class="text-2xl font-extrabold">Resume medis</h1>
	</div>
	<Button onclick={() => window.print()} disabled={!rec}>Cetak</Button>
</div>

<FormError message={failure} />

{#if rec}
	{#if !notes.length}
		<p class="text-sm text-muted-foreground print:hidden">
			Catatan pemeriksaan yang belum ditandatangani tidak ikut di sini.
		</p>
	{/if}
	<Card class="print:border-0 print:shadow-none" contentClass="grid gap-4 text-sm">
		<Letterhead />
		<h2 class="text-center font-heading text-lg font-bold uppercase">Resume medis</h2>
		<dl class="grid gap-x-6 gap-y-1 sm:grid-cols-2 print:grid-cols-2">
			{#each [['Nama', rec.patient.full_name], ['No. RM', rec.patient.mrn], ['Tanggal lahir', formatDate(rec.patient.birth_date)], ['Jenis kelamin', t(`sex.${rec.patient.sex}`)], ['Tanggal kunjungan', formatDate(rec.visit.visit_date)], ['Unit', rec.visit.unit_name], ['Dokter', rec.visit.practitioner_name ?? '-'], ['Cara bayar', t(`payer.${rec.visit.payer}`)]] as [label, text] (label)}
				<div>
					<dt class="inline text-muted-foreground">{label}:</dt>
					<dd class="inline">{text}</dd>
				</div>
			{/each}
		</dl>
		<dl class="grid gap-3">
			{#each parts as [label, text] (label)}
				<div
					class="grid gap-0.5 break-inside-avoid sm:grid-cols-[12rem_1fr] print:grid-cols-[12rem_1fr]"
				>
					<dt class="font-semibold">{label}</dt>
					<dd class="whitespace-pre-line">{text}</dd>
				</div>
			{/each}
		</dl>
		<div class="ml-auto grid min-w-56 break-inside-avoid gap-1 pt-4 text-center">
			<p>{place ? `${place}, ` : ''}{formatDate(today())}</p>
			<p>Dokter yang memeriksa,</p>
			<div class="h-20"></div>
			<p class="font-semibold underline">{rec.visit.practitioner_name ?? '................'}</p>
		</div>
	</Card>
{/if}
