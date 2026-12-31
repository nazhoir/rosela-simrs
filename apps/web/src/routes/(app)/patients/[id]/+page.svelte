<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- One patient: identity (opening it is recorded in the audit log),
     corrections, and the latest visits. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { patientForm } from '@rosela/forms';
	import { errorText, formatDateTime, t } from '@rosela/i18n';
	import { Badge, Button, Card, DataTable, Dialog, Table } from '@rosela/ui';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import Immunizations from '#lib/components/immunizations.svelte';
	import PatientDeath from '#lib/components/patient-death.svelte';
	import PatientDetails from '#lib/components/patient-details.svelte';
	import PatientFiles from '#lib/components/patient-files.svelte';
	import PatientForm, { fromPatient } from '#lib/components/patient-form.svelte';
	import PortalAccess from '#lib/components/portal-access.svelte';
	import { levelTone } from '#lib/clinical-forms.js';
	import { validate } from '#lib/forms.js';
	import { formatDate } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';

	const facility_id = session.facilityId!;
	const patient_id = $derived(page.params.id!);
	let patient = $state<Schemas['Patient'] | null>(null);
	let visits = $state<Schemas['Visit'][]>([]);
	let forms = $state<Schemas['FormEntry'][]>([]);
	let editing = $state(false);
	let form = $state(fromPatient({}));
	let errors = $state<Record<string, string>>({});
	let failure = $state<string | null>(null);
	let saved = $state(false);
	let busy = $state(false);

	async function load(id: string) {
		failure = null;
		const path = { facility_id, patient_id: id };
		const [p, v] = await Promise.all([
			api.GET('/api/v1/facilities/{facility_id}/patients/{patient_id}', { params: { path } }),
			api.GET('/api/v1/facilities/{facility_id}/patients/{patient_id}/visits', {
				params: { path }
			})
		]);
		if (p.data) {
			patient = p.data;
			form = fromPatient(p.data);
		} else failure = errorText(p.error);
		visits = v.data?.items ?? [];
		if (session.can('emr.record.read')) {
			const f = await api.GET('/api/v1/facilities/{facility_id}/patients/{patient_id}/forms', {
				params: { path }
			});
			forms = f.data?.items ?? [];
		}
	}
	$effect(() => {
		load(patient_id);
	});

	function start() {
		if (!patient) return;
		form = fromPatient(patient);
		errors = {};
		failure = null;
		saved = false;
		editing = true;
	}

	async function save(e: SubmitEvent) {
		e.preventDefault();
		failure = null;
		saved = false;
		const v = validate(patientForm, form);
		errors = v.errors ?? {};
		if (!v.data) {
			failure = 'Periksa isian yang ditandai.';
			return;
		}
		busy = true;
		const { data, error } = await api.PUT(
			'/api/v1/facilities/{facility_id}/patients/{patient_id}',
			{ params: { path: { facility_id, patient_id } }, body: v.data }
		);
		busy = false;
		if (data) {
			patient = data;
			form = fromPatient(data);
			editing = false;
			saved = true;
		} else failure = errorText(error);
	}

	const facts = $derived(
		patient
			? [
					['No. RM', patient.mrn],
					['NIK', patient.nik ?? t(`nik_reason.${patient.nik_absent_reason}`)],
					[
						'Tempat, tanggal lahir',
						`${patient.birth_place ?? '-'}, ${formatDate(patient.birth_date)}`
					],
					['Jenis kelamin', t(`sex.${patient.sex}`)],
					['Agama', patient.religion ? t(`religion.${patient.religion}`) : '-'],
					['Pendidikan', patient.education ? t(`education.${patient.education}`) : '-'],
					[
						'Status perkawinan',
						patient.marital_status ? t(`marital.${patient.marital_status}`) : '-'
					],
					['Pekerjaan', patient.occupation ?? '-'],
					['Nomor HP', patient.phone ?? '-'],
					[
						'Alamat',
						[patient.address, patient.village, patient.district, patient.regency, patient.province]
							.filter(Boolean)
							.join(', ') || '-'
					],
					['Nama ibu kandung', patient.mother_name ?? '-'],
					[
						'Kontak darurat',
						patient.emergency_name
							? `${patient.emergency_name} ${patient.emergency_phone ?? ''}`
							: '-'
					],
					['ID SATUSEHAT', patient.ihs_number ?? 'Belum terhubung']
				]
			: []
	);
</script>

<div class="flex flex-wrap items-end justify-between gap-3">
	<div class="grid gap-1">
		<p class="text-sm text-muted-foreground">Pasien › {patient?.mrn ?? ''}</p>
		<h1 class="text-3xl font-extrabold tracking-tight">{patient?.full_name ?? 'Pasien'}</h1>
	</div>
	{#if patient}
		<div class="flex flex-wrap gap-2">
			{#if session.can('emr.record.read')}
				<Button
					variant="outline"
					href={resolve('/(app)/patients/[id]/overview', { id: patient_id })}
				>
					Ringkasan riwayat
				</Button>
			{/if}
			{#if session.can('patient.patient.manage')}
				<Button variant="outline" onclick={start}>Perbaiki identitas</Button>
			{/if}
		</div>
	{/if}
</div>

<FormError message={editing ? null : failure} />
{#if saved}<p class="text-sm text-accent-foreground" role="status">Perubahan disimpan.</p>{/if}

{#if patient}
	<PatientDeath patientId={patient_id} />

	<Card title="Identitas">
		<dl class="grid gap-x-6 gap-y-3 text-sm sm:grid-cols-2 lg:grid-cols-3">
			{#each facts as [label, value] (label)}
				<div class="grid gap-0.5">
					<dt class="text-muted-foreground">{label}</dt>
					<dd class={label === 'No. RM' || label === 'NIK' ? 'font-mono' : ''}>{value}</dd>
				</div>
			{/each}
		</dl>
		<p class="mt-4 text-xs text-muted-foreground">
			Didaftarkan {formatDateTime(patient.created_at)}, terakhir diubah {formatDateTime(
				patient.updated_at
			)}.
		</p>
	</Card>

	<PatientDetails patientId={patient_id} />

	{#if session.can('emr.record.read')}
		<Immunizations patientId={patient_id} />
	{/if}

	{#if session.can('emr.record.read') || session.can('emr.file.manage')}
		<PatientFiles patientId={patient_id} />
	{/if}

	{#if session.can('portal.access.manage')}
		<PortalAccess patientId={patient_id} />
	{/if}

	<Card title="Riwayat kunjungan">
		<DataTable columns={['Tanggal', 'Poli', 'Dokter', 'Antrean', 'Status']} rows={visits}>
			{#snippet row(v)}
				<Table.Cell class="px-3 py-2">{formatDate(v.visit_date)}</Table.Cell>
				<Table.Cell class="px-3 py-2">{v.unit_name}</Table.Cell>
				<Table.Cell class="px-3 py-2">{v.practitioner_name ?? '-'}</Table.Cell>
				<Table.Cell class="px-3 py-2 font-mono">{v.queue_code}</Table.Cell>
				<Table.Cell class="px-3 py-2"><Badge>{t(`visit.status.${v.status}`)}</Badge></Table.Cell>
			{/snippet}
		</DataTable>
	</Card>

	{#if session.can('emr.record.read')}
		<Card title="Skrining dan formulir">
			<DataTable
				columns={['Tanggal', 'Formulir', 'Hasil', 'Petugas']}
				rows={forms}
				empty="Belum ada formulir yang ditandatangani."
			>
				{#snippet row(f)}
					<Table.Cell class="px-3 py-2">
						{f.signed_at ? formatDateTime(f.signed_at) : '-'}
					</Table.Cell>
					<Table.Cell class="px-3 py-2">
						<a
							class="text-primary underline"
							href={resolve('/(app)/forms/[formId]', { formId: f.id })}
						>
							{f.title}
						</a>
					</Table.Cell>
					<Table.Cell class="px-3 py-2">
						<Badge tone={levelTone(f.level)}>{f.outcome}</Badge>
					</Table.Cell>
					<Table.Cell class="px-3 py-2">{f.author_name}</Table.Cell>
				{/snippet}
			</DataTable>
		</Card>
	{/if}
{/if}

<Dialog
	bind:open={editing}
	title="Perbaiki identitas"
	description="Nomor rekam medis tidak berubah. Setiap perbaikan tercatat di log audit."
	size="xl"
	error={failure}
	onclose={() => (failure = null)}
>
	<form class="grid gap-6" onsubmit={save} novalidate>
		<PatientForm bind:value={form} {errors} />
		<FormActions loading={busy} oncancel={() => (editing = false)} />
	</form>
</Dialog>
