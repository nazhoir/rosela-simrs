<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Examination (approved design "Rekam medis"): CPPT in SOAP form with the
     triage vital signs, ICD-10 diagnoses, ICD-9-CM procedures and the
     e-prescription, then sign and finish. The draft saves itself. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
	import { Badge, Button, Card, Field, Select, Textarea } from '@rosela/ui';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { api } from '#lib/api.js';
	import BpjsVisit from '#lib/components/bpjs-visit.svelte';
	import InhealthVisit from '#lib/components/inhealth-visit.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import LabOrders from '#lib/components/lab-orders.svelte';
	import LabStudies from '#lib/components/lab-studies.svelte';
	import PatientFiles from '#lib/components/patient-files.svelte';
	import RadiologyOrders from '#lib/components/radiology-orders.svelte';
	import TemplatePicker from '#lib/components/template-picker.svelte';
	import VisitBirths from '#lib/components/visit-births.svelte';
	import VisitConsultations from '#lib/components/visit-consultations.svelte';
	import VisitForms from '#lib/components/visit-forms.svelte';
	import VisitReferrals from '#lib/components/visit-referrals.svelte';
	import { formatDate, formatTime, sexShort } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';
	import Allergies from './allergies.svelte';
	import Coding from './coding.svelte';
	import Prescription from './prescription.svelte';
	import SignedNotes from './signed-notes.svelte';

	const facility_id = session.facilityId!;
	const visit_id = $derived(page.params.visitId!);
	let rec = $state<Schemas['ClinicalRecord'] | null>(null);
	const prognoses: Schemas['Prognosis'][] = ['good', 'fair', 'guarded', 'poor'];
	const emptySoap = {
		subjective: '',
		objective: '',
		assessment: '',
		plan: '',
		prognosis: '' as Schemas['Prognosis'] | ''
	};
	let soap = $state({ ...emptySoap });
	let prescription = $state<Prescription>();
	let savedAt = $state<string | null>(null);
	let dirty = $state(false);
	let failure = $state<string | null>(null);
	let busy = $state(false);
	let timer: ReturnType<typeof setTimeout> | undefined;

	const myDraft = $derived(rec?.notes.find((n) => n.is_mine && n.status === 'draft') ?? null);
	const signed = $derived(rec?.notes.filter((n) => n.status === 'signed') ?? []);
	/** The note is signed already: nothing is left to sign when finishing. */
	const onlyFinish = $derived(!myDraft && !dirty && signed.length > 0);
	const vitals = $derived(rec?.vitals[0] ?? null);
	const activeDx = $derived(rec?.diagnoses.filter((d) => !d.removed_at) ?? []);
	const hasPrimary = $derived(activeDx.some((d) => d.kind === 'primary'));
	const primary = $derived(activeDx.find((d) => d.kind === 'primary'));
	const primaryText = $derived(primary ? `${primary.code} ${primary.display}` : undefined);
	const open = $derived(
		!!rec && ['waiting', 'ready', 'called', 'in_exam'].includes(rec.visit.status)
	);
	const can = {
		note: session.can('emr.note.write'),
		finish: session.can('visit.queue.manage')
	};

	async function load(id: string) {
		const { data, error } = await api.GET(
			'/api/v1/facilities/{facility_id}/visits/{visit_id}/record',
			{ params: { path: { facility_id, visit_id: id } } }
		);
		if (!data) {
			failure = errorText(error);
			return;
		}
		rec = data;
		const draft = data.notes.find((n) => n.is_mine && n.status === 'draft');
		if (draft && !dirty) {
			soap = {
				subjective: draft.subjective ?? '',
				objective: draft.objective ?? '',
				assessment: draft.assessment ?? '',
				plan: draft.plan ?? '',
				prognosis: draft.prognosis ?? ''
			};
			savedAt = draft.updated_at;
		}
	}
	$effect(() => {
		void load(visit_id);
	});
	const reload = () => void load(visit_id);

	function edited() {
		dirty = true;
		clearTimeout(timer);
		timer = setTimeout(saveDraft, 2000);
	}

	async function saveDraft() {
		clearTimeout(timer);
		if (!dirty || !can.note || !rec?.editable) return true;
		const { data, error } = await api.PUT(
			'/api/v1/facilities/{facility_id}/visits/{visit_id}/note',
			{
				params: { path: { facility_id, visit_id } },
				body: { ...soap, prognosis: soap.prognosis || undefined }
			}
		);
		if (!data) {
			failure = errorText(error);
			return false;
		}
		dirty = false;
		savedAt = data.updated_at;
		return true;
	}

	async function signAndFinish(finish: boolean) {
		failure = null;
		busy = true;
		// Decided before saving: a draft saved just now still has to be signed.
		const justFinish = finish && onlyFinish;
		if (await saveDraft()) failure = (await prescription?.save()) ?? null;
		if (failure) {
			busy = false;
			return;
		}
		const params = { path: { facility_id, visit_id } };
		const { error } = justFinish
			? await api.POST('/api/v1/facilities/{facility_id}/visits/{visit_id}/finish', { params })
			: await api.POST('/api/v1/facilities/{facility_id}/visits/{visit_id}/note/sign', {
					params,
					body: { finish }
				});
		busy = false;
		if (error) {
			failure = errorText(error);
			return;
		}
		if (finish) goto(resolve('/(app)/queue'));
		else {
			soap = { ...emptySoap };
			savedAt = null;
			await load(visit_id);
		}
	}

	const initials = $derived(
		(rec?.patient.full_name ?? '')
			.split(/\s+/)
			.slice(0, 2)
			.map((w) => w[0]?.toUpperCase() ?? '')
			.join('')
	);
	const vitalChips = $derived(
		vitals
			? [
					['TD', vitals.systolic != null ? `${vitals.systolic}/${vitals.diastolic}` : null, 'mmHg'],
					['Nadi', vitals.pulse, 'x/menit'],
					['Suhu', vitals.temperature, '°C'],
					['RR', vitals.respiratory_rate, 'x/menit'],
					['SpO2', vitals.oxygen_saturation, '%'],
					['BB', vitals.weight, 'kg'],
					['TB', vitals.height, 'cm'],
					['IMT', vitals.bmi, 'kg/m²']
				].filter(([, v]) => v != null)
			: []
	);
</script>

{#if rec}
	<Card contentClass="flex flex-wrap items-center justify-between gap-4">
		<div class="flex items-center gap-4">
			<span
				class="grid size-14 place-items-center rounded-full bg-secondary font-heading text-xl font-bold text-secondary-foreground"
			>
				{initials}
			</span>
			<div class="grid gap-0.5">
				<h1 class="text-2xl font-extrabold">{rec.patient.full_name}</h1>
				<p class="text-sm text-muted-foreground">
					No. RM {rec.patient.mrn} · {sexShort(rec.patient.sex)} · {rec.visit.age_years} th ({formatDate(
						rec.patient.birth_date
					)}) · {t(`payer.${rec.visit.payer}`)}
				</p>
				<div class="flex flex-wrap gap-1.5">
					{#each rec.allergies as a (a.id)}
						<Badge tone="danger">Alergi: {a.substance}</Badge>
					{:else}
						<span class="text-xs text-muted-foreground">Tidak ada alergi tercatat</span>
					{/each}
				</div>
			</div>
		</div>
		<div class="text-right text-sm">
			<p class="font-mono text-lg font-bold">{rec.visit.queue_code}</p>
			<p class="text-muted-foreground">
				{rec.visit.unit_name} · kunjungan ke-{rec.history.length + 1}
			</p>
			<Badge>{t(`visit.status.${rec.visit.status}`)}</Badge>
			<div class="mt-2 flex flex-wrap justify-end gap-3">
				<a
					class="text-primary underline"
					href={resolve('/(app)/patients/[id]/overview', { id: rec.patient.id })}
				>
					Ringkasan riwayat
				</a>
				<a
					class="text-primary underline"
					href={resolve('/(app)/exam/[visitId]/resume', { visitId: visit_id })}
				>
					Resume medis
				</a>
			</div>
		</div>
	</Card>

	<FormError message={failure} />

	<div class="flex flex-wrap items-start gap-4">
		<div class="grid min-w-0 flex-[999_1_600px] gap-4">
			<Card contentClass="grid gap-4">
				<h2 class="text-lg font-bold">CPPT / SOAP</h2>
				{#if !rec.editable}
					<p class="text-sm text-muted-foreground">
						Rekam medis kunjungan ini sudah ditutup dan hanya bisa dibaca.
					</p>
				{:else if can.note}
					<Field label="S · Subjective" id="s">
						<Textarea id="s" bind:value={soap.subjective} oninput={edited} rows={3} />
					</Field>
					<div class="grid gap-2">
						<Field label="O · Objective" id="o">
							<TemplatePicker
								list="examination"
								text={soap.objective}
								onpick={(v) => {
									soap.objective = v;
									edited();
								}}
							/>
							<Textarea id="o" bind:value={soap.objective} oninput={edited} rows={3} />
						</Field>
						{#if vitals}
							<div class="flex flex-wrap gap-2 text-sm">
								<span class="text-muted-foreground">
									Tanda vital dari triase {formatTime(vitals.recorded_at)}:
								</span>
								{#each vitalChips as [label, value, unit] (label)}
									<span class="rounded-md bg-muted px-2 py-0.5 tabular-nums">
										{label} <strong>{value}</strong>
										{unit}
									</span>
								{/each}
							</div>
						{/if}
					</div>
					<Field label="A · Assessment" id="a">
						<Textarea id="a" bind:value={soap.assessment} oninput={edited} rows={2} />
					</Field>
					<Field label="Prognosis (opsional)" id="prognosis">
						<Select id="prognosis" bind:value={soap.prognosis} onchange={edited}>
							<option value="">Belum ditulis</option>
							{#each prognoses as x (x)}<option value={x}>{t(`prognosis.${x}`)}</option>{/each}
						</Select>
					</Field>
					<Field label="P · Plan" id="p">
						<Textarea id="p" bind:value={soap.plan} oninput={edited} rows={3} />
					</Field>
				{/if}
			</Card>

			<Coding {rec} {hasPrimary} onchange={reload} />

			<Prescription bind:this={prescription} {rec} visitOpen={open} onchange={reload} />

			{#if rec.editable && can.note}
				<Card
					class="sticky bottom-0 shadow-sm"
					contentClass="flex flex-wrap items-center justify-between gap-3"
				>
					<p class="text-sm text-muted-foreground">
						{#if dirty}Menyimpan…{:else if savedAt}Tersimpan otomatis {formatTime(
								savedAt
							)}{:else}Draf belum dibuat{/if}
						· {rec.inpatient
							? 'pasien rawat inap dipulangkan di halaman Rawat inap'
							: 'encounter dikirim ke SATUSEHAT setelah ditandatangani'}
						{#if can.finish && open && !rec.inpatient && !hasPrimary}
							<span class="block">Isi diagnosis primer untuk menyelesaikan pemeriksaan.</span>
						{/if}
					</p>
					<div class="flex flex-wrap gap-2">
						<Button
							variant="outline"
							loading={busy}
							disabled={!myDraft && !dirty}
							onclick={() => signAndFinish(false)}
						>
							Tanda tangani catatan
						</Button>
						{#if can.finish && open && !rec.inpatient}
							<Button loading={busy} disabled={!hasPrimary} onclick={() => signAndFinish(true)}>
								{onlyFinish ? 'Selesaikan pemeriksaan' : 'Tanda tangani dan selesai'}
							</Button>
						{/if}
					</div>
				</Card>
			{/if}
		</div>

		<aside class="grid min-w-64 flex-[1_1_300px] gap-4">
			<SignedNotes notes={signed} onchange={reload} />

			<VisitForms
				visitId={visit_id}
				editable={rec.editable}
				patient={{
					sex: rec.patient.sex,
					birthDate: rec.patient.birth_date,
					visitDate: rec.visit.visit_date
				}}
			/>

			{#if session.can('lab.order.read')}
				<LabOrders visitId={visit_id} {open} />
				<LabStudies visitId={visit_id} {open} />
			{/if}
			{#if session.can('radiology.order.read')}
				<RadiologyOrders visitId={visit_id} {open} />
			{/if}
			<VisitConsultations visitId={visit_id} editable={rec.editable} />
			{#if session.can('visit.referral.manage')}
				<VisitReferrals visitId={visit_id} diagnosis={primaryText} />
			{/if}
			{#if rec.patient.sex === 'female'}
				<VisitBirths visitId={visit_id} />
			{/if}
			<PatientFiles patientId={rec.patient.id} visitId={visit_id} />
			{#if rec?.visit.payer === 'bpjs'}
				<BpjsVisit visitId={visit_id} />
			{:else if rec?.visit}
				<InhealthVisit visitId={visit_id} />
			{/if}

			<Allergies {rec} onchange={reload} />

			{#if session.can('emr.medication.read')}
				<Card title="Pemberian obat" contentClass="grid justify-items-start gap-3">
					<p class="text-sm text-muted-foreground">
						Obat yang sudah diserahkan, tiap pemberian, dan BMHP yang dipakai langsung.
					</p>
					<Button
						size="sm"
						variant="outline"
						href={resolve('/(app)/medication/[visitId]', { visitId: visit_id })}
					>
						Buka pemberian obat
					</Button>
				</Card>
			{/if}

			<Card title="Riwayat kunjungan">
				<ul class="grid gap-2 text-sm">
					{#each rec.history as h (h.visit_id)}
						<li class="grid gap-0.5">
							<span class="font-semibold">{formatDate(h.visit_date)} · {h.unit_name}</span>
							<span class="text-muted-foreground">
								{h.primary_code ? `${h.primary_code} ${h.primary_display}` : 'Tanpa diagnosis'}
							</span>
						</li>
					{:else}
						<li class="text-muted-foreground">Kunjungan pertama.</li>
					{/each}
				</ul>
			</Card>
		</aside>
	</div>
{:else if failure}
	<FormError message={failure} />
{:else}
	<p class="text-muted-foreground">Memuat…</p>
{/if}
