<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Examination (approved design "Rekam medis"): CPPT in SOAP form with the
     triage vital signs, ICD-10 diagnoses, ICD-9-CM procedures and the
     e-prescription, then sign and finish. The draft saves itself. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatDateTime, t } from '@rosela/i18n';
	import { Badge, Button, Card, Dialog, Field, Input, Select, Textarea } from '@rosela/ui';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { api } from '#lib/api.js';
	import BpjsVisit from '#lib/components/bpjs-visit.svelte';
	import CodeSearch from '#lib/components/code-search.svelte';
	import FormActions from '#lib/components/form-actions.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import LabOrders from '#lib/components/lab-orders.svelte';
	import RadiologyOrders from '#lib/components/radiology-orders.svelte';
	import { formatDate, formatTime, sexShort } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';

	type Item = {
		drug_id: string;
		drug_name: string;
		dose: string;
		frequency: string;
		route: Schemas['Route'];
		quantity: string;
		instructions: string;
	};

	const facility_id = session.facilityId!;
	const visit_id = $derived(page.params.visitId!);
	let rec = $state<Schemas['ClinicalRecord'] | null>(null);
	let soap = $state({ subjective: '', objective: '', assessment: '', plan: '' });
	let items = $state<Item[]>([]);
	let rxNote = $state('');
	let savedAt = $state<string | null>(null);
	let dirty = $state(false);
	let rxDirty = $state(false);
	let failure = $state<string | null>(null);
	let busy = $state(false);
	let kind = $state<'primary' | 'secondary'>('primary');
	let caseStatus = $state<'new' | 'old'>('new');
	let allergy = $state({ substance: '', reaction: '' });
	let correcting = $state<Schemas['Note'] | null>(null);
	let correction = $state({ subjective: '', objective: '', assessment: '', plan: '', reason: '' });
	let dialog = $state<'diagnosis' | 'drug' | 'correction' | 'remove' | 'allergy' | null>(null);
	/** The diagnosis picked in the dialog, not saved yet. */
	let code = $state<Schemas['Icd10Code'] | null>(null);
	/** The medicine edited in the dialog and its place in the list; null adds one. */
	let drug = $state<Item | null>(null);
	let drugAt = $state<number | null>(null);
	let removing = $state<{ what: 'diagnosis' | 'procedure'; id: string; code: string } | null>(null);
	let removeReason = $state('');
	let timer: ReturnType<typeof setTimeout> | undefined;

	const myDraft = $derived(rec?.notes.find((n) => n.is_mine && n.status === 'draft') ?? null);
	const signed = $derived(rec?.notes.filter((n) => n.status === 'signed') ?? []);
	/** The note is signed already: nothing is left to sign when finishing. */
	const onlyFinish = $derived(!myDraft && !dirty && signed.length > 0);
	const vitals = $derived(rec?.vitals[0] ?? null);
	const activeDx = $derived(rec?.diagnoses.filter((d) => !d.removed_at) ?? []);
	const hasPrimary = $derived(activeDx.some((d) => d.kind === 'primary'));
	const open = $derived(
		!!rec && ['waiting', 'ready', 'called', 'in_exam'].includes(rec.visit.status)
	);
	// An inpatient writes one prescription after another; the latest one,
	// once sent, joins the earlier ones and the form starts empty.
	const rxSent = $derived(
		rec?.prescription && rec.prescription.status !== 'draft' ? rec.prescription : null
	);
	const rxEditable = $derived(open && (!rxSent || !!rec?.inpatient));
	const earlierRx = $derived(
		rec?.inpatient && rxSent
			? [rxSent, ...(rec?.earlier_prescriptions ?? [])]
			: (rec?.earlier_prescriptions ?? [])
	);
	const can = {
		note: session.can('emr.note.write'),
		dx: session.can('emr.diagnosis.write'),
		rx: session.can('emr.prescription.write'),
		allergy: session.can('emr.allergy.write'),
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
				plan: draft.plan ?? ''
			};
			savedAt = draft.updated_at;
		}
		if (!rxDirty) {
			const current =
				data.inpatient && data.prescription?.status !== 'draft' ? null : data.prescription;
			items = (current?.items ?? []).map((i) => ({
				drug_id: i.drug_id,
				drug_name: i.drug_name,
				dose: i.dose,
				frequency: i.frequency,
				route: i.route,
				quantity: i.quantity,
				instructions: i.instructions ?? ''
			}));
			rxNote = current?.note ?? '';
		}
	}
	$effect(() => {
		void load(visit_id);
	});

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
			{ params: { path: { facility_id, visit_id } }, body: soap }
		);
		if (!data) {
			failure = errorText(error);
			return false;
		}
		dirty = false;
		savedAt = data.updated_at;
		return true;
	}

	async function savePrescription(next: Item[] = items) {
		if (!rxDirty && next === items) return true;
		const { error } = await api.PUT(
			'/api/v1/facilities/{facility_id}/visits/{visit_id}/prescription',
			{
				params: { path: { facility_id, visit_id } },
				body: {
					note: rxNote || undefined,
					items: next.map((i) => ({
						drug_id: i.drug_id,
						dose: i.dose,
						frequency: i.frequency,
						route: i.route,
						quantity: i.quantity,
						instructions: i.instructions || undefined
					}))
				}
			}
		);
		if (error) {
			failure = errorText(error);
			return false;
		}
		items = next;
		rxDirty = false;
		return true;
	}

	// Inpatient: the draft goes to the pharmacy now.
	async function submitPrescription() {
		failure = null;
		busy = true;
		if (!(await savePrescription())) {
			busy = false;
			return;
		}
		const { error } = await api.POST(
			'/api/v1/facilities/{facility_id}/visits/{visit_id}/prescription/submit',
			{ params: { path: { facility_id, visit_id } } }
		);
		busy = false;
		if (error) {
			failure = errorText(error);
			return;
		}
		items = [];
		rxNote = '';
		await load(visit_id);
	}

	async function signAndFinish(finish: boolean) {
		failure = null;
		busy = true;
		// Decided before saving: a draft saved just now still has to be signed.
		const justFinish = finish && onlyFinish;
		const ok = (await saveDraft()) && (await savePrescription());
		if (!ok) {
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
			soap = { subjective: '', objective: '', assessment: '', plan: '' };
			savedAt = null;
			await load(visit_id);
		}
	}

	async function searchIcd10(q: string) {
		const { data } = await api.GET('/api/v1/terminology/icd10', { params: { query: { q } } });
		return data?.items ?? [];
	}
	async function searchIcd9(q: string) {
		const { data } = await api.GET('/api/v1/terminology/icd9cm', { params: { query: { q } } });
		return data?.items ?? [];
	}
	async function searchDrugs(q: string) {
		const { data } = await api.GET('/api/v1/facilities/{facility_id}/drugs', {
			params: { path: { facility_id }, query: { q } }
		});
		return data?.items ?? [];
	}

	function openDiagnosis() {
		failure = null;
		code = null;
		kind = hasPrimary ? 'secondary' : 'primary';
		caseStatus = 'new';
		dialog = 'diagnosis';
	}

	async function addDiagnosis(e: SubmitEvent) {
		e.preventDefault();
		if (!code) return;
		failure = null;
		busy = true;
		const { error } = await api.POST(
			'/api/v1/facilities/{facility_id}/visits/{visit_id}/diagnoses',
			{
				params: { path: { facility_id, visit_id } },
				body: { code: code.code, kind, case_status: caseStatus }
			}
		);
		busy = false;
		if (error) {
			failure = errorText(error);
			return;
		}
		dialog = null;
		await load(visit_id);
	}

	function startRemove(what: 'diagnosis' | 'procedure', id: string, removed: string) {
		failure = null;
		removing = { what, id, code: removed };
		removeReason = '';
		dialog = 'remove';
	}

	async function remove(e: SubmitEvent) {
		e.preventDefault();
		if (!removing) return;
		busy = true;
		const body = { reason: removeReason };
		const { error } =
			removing.what === 'diagnosis'
				? await api.POST(
						'/api/v1/facilities/{facility_id}/visits/{visit_id}/diagnoses/{diagnosis_id}/remove',
						{ params: { path: { facility_id, visit_id, diagnosis_id: removing.id } }, body }
					)
				: await api.POST(
						'/api/v1/facilities/{facility_id}/visits/{visit_id}/procedures/{procedure_id}/remove',
						{ params: { path: { facility_id, visit_id, procedure_id: removing.id } }, body }
					);
		busy = false;
		if (error) {
			failure = errorText(error);
			return;
		}
		dialog = null;
		await load(visit_id);
	}

	async function addProcedure(c: Schemas['Icd10Code']) {
		failure = null;
		const { error } = await api.POST(
			'/api/v1/facilities/{facility_id}/visits/{visit_id}/procedures',
			{ params: { path: { facility_id, visit_id } }, body: { code: c.code, quantity: 1 } }
		);
		if (error) failure = errorText(error);
		await load(visit_id);
	}

	function openDrug(at: number | null) {
		failure = null;
		drugAt = at;
		drug = at === null ? null : { ...items[at]! };
		dialog = 'drug';
	}

	function pickDrug(d: Schemas['Drug']) {
		drug = {
			drug_id: d.id,
			drug_name: d.strength ? `${d.name} ${d.strength}` : d.name,
			dose: `1 ${d.unit}`,
			frequency: '',
			route: 'oral',
			quantity: '',
			instructions: ''
		};
	}

	async function saveDrug(e: SubmitEvent) {
		e.preventDefault();
		if (!drug) return;
		failure = null;
		busy = true;
		const edited = { ...drug, quantity: drug.quantity.trim().replace(',', '.') };
		const next =
			drugAt === null ? [...items, edited] : items.map((i, n) => (n === drugAt ? edited : i));
		if (await savePrescription(next)) dialog = null;
		busy = false;
	}

	async function removeDrug(at: number) {
		failure = null;
		await savePrescription(items.filter((_, n) => n !== at));
	}

	function openAllergy() {
		failure = null;
		allergy = { substance: '', reaction: '' };
		dialog = 'allergy';
	}

	async function addAllergy(e: SubmitEvent) {
		e.preventDefault();
		if (!rec) return;
		failure = null;
		busy = true;
		const { error } = await api.POST(
			'/api/v1/facilities/{facility_id}/patients/{patient_id}/allergies',
			{
				params: { path: { facility_id, patient_id: rec.patient.id } },
				body: { substance: allergy.substance, reaction: allergy.reaction || undefined }
			}
		);
		busy = false;
		if (error) {
			failure = errorText(error);
			return;
		}
		dialog = null;
		await load(visit_id);
	}

	function startCorrection(n: Schemas['Note']) {
		failure = null;
		correcting = n;
		dialog = 'correction';
		correction = {
			subjective: n.subjective ?? '',
			objective: n.objective ?? '',
			assessment: n.assessment ?? '',
			plan: n.plan ?? '',
			reason: ''
		};
	}

	async function saveCorrection(e: SubmitEvent) {
		e.preventDefault();
		if (!correcting) return;
		const { error } = await api.POST('/api/v1/facilities/{facility_id}/notes/{note_id}/correct', {
			params: { path: { facility_id, note_id: correcting.id } },
			body: correction
		});
		if (error) {
			failure = errorText(error);
			return;
		}
		dialog = null;
		await load(visit_id);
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
	<header class="flex flex-wrap items-center justify-between gap-4 rounded-xl border bg-card p-5">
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
		</div>
	</header>

	<FormError message={dialog ? null : failure} />

	<div class="flex flex-wrap items-start gap-4">
		<div class="grid min-w-0 flex-[999_1_600px] gap-4">
			<section class="grid gap-4 rounded-xl border bg-card p-5">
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
					<Field label="P · Plan" id="p">
						<Textarea id="p" bind:value={soap.plan} oninput={edited} rows={3} />
					</Field>
				{/if}
			</section>

			<section class="grid gap-3 rounded-xl border bg-card p-5">
				<h2 class="text-lg font-bold">Diagnosis ICD-10</h2>
				<ul class="grid gap-2">
					{#each rec.diagnoses as d (d.id)}
						<li
							class="flex flex-wrap items-center justify-between gap-2 rounded-lg border px-3 py-2 {d.removed_at
								? 'opacity-60'
								: ''}"
						>
							<span class={d.removed_at ? 'line-through' : ''}>
								<span class="font-mono font-semibold">{d.code}</span>
								{d.display}
							</span>
							<span class="flex items-center gap-2">
								<Badge tone={d.kind === 'primary' ? 'primary' : 'neutral'}>
									{t(`diagnosis.kind.${d.kind}`)}
								</Badge>
								<span class="text-xs text-muted-foreground">
									{t(`diagnosis.case.${d.case_status}`)}
								</span>
								{#if d.removed_at}
									<span class="text-xs text-muted-foreground">Dikeluarkan: {d.removed_reason}</span>
								{:else if can.dx && rec.editable}
									<Button
										size="sm"
										variant="ghost"
										onclick={() => startRemove('diagnosis', d.id, d.code)}
									>
										Keluarkan
									</Button>
								{/if}
							</span>
						</li>
					{:else}
						<li class="text-sm text-muted-foreground">Belum ada diagnosis.</li>
					{/each}
				</ul>
				{#if can.dx && rec.editable}
					<div>
						<Button size="sm" variant="outline" onclick={openDiagnosis}>Tambah diagnosis</Button>
					</div>
				{/if}
			</section>

			<section class="grid gap-3 rounded-xl border bg-card p-5">
				<h2 class="text-lg font-bold">Tindakan ICD-9-CM</h2>
				<ul class="grid gap-2">
					{#each rec.procedures as p (p.id)}
						<li
							class="flex flex-wrap items-center justify-between gap-2 rounded-lg border px-3 py-2 {p.removed_at
								? 'opacity-60'
								: ''}"
						>
							<span class={p.removed_at ? 'line-through' : ''}>
								<span class="font-mono font-semibold">{p.code}</span>
								{p.display} × {p.quantity}
							</span>
							{#if p.removed_at}
								<span class="text-xs text-muted-foreground">Dikeluarkan: {p.removed_reason}</span>
							{:else if can.dx && rec.editable}
								<Button
									size="sm"
									variant="ghost"
									onclick={() => startRemove('procedure', p.id, p.code)}
								>
									Keluarkan
								</Button>
							{/if}
						</li>
					{:else}
						<li class="text-sm text-muted-foreground">Belum ada tindakan.</li>
					{/each}
				</ul>
				{#if can.dx && rec.editable}
					<CodeSearch
						id="icd9"
						label="Cari kode atau nama tindakan"
						search={searchIcd9}
						pick={addProcedure}
						key={(c) => c.code}
					>
						{#snippet item(c)}<span class="font-mono font-semibold">{c.code}</span>
							{c.display}{/snippet}
					</CodeSearch>
				{/if}
			</section>

			<section class="grid gap-3 rounded-xl border bg-card p-5">
				<div class="flex flex-wrap items-center justify-between gap-2">
					<h2 class="text-lg font-bold">
						{rec.inpatient
							? 'Resep elektronik rawat inap'
							: 'Resep elektronik ke Farmasi rawat jalan'}
					</h2>
					{#if rec.prescription && !(rec.inpatient && rxSent)}
						<Badge>{t(`prescription.status.${rec.prescription.status}`)}</Badge>
					{/if}
				</div>
				<div class="overflow-x-auto">
					<table class="w-full text-left text-sm">
						<thead class="border-b text-muted-foreground">
							<tr>
								<th class="px-2 py-2 font-medium">Obat</th>
								<th class="px-2 py-2 font-medium">Dosis</th>
								<th class="px-2 py-2 font-medium">Aturan pakai</th>
								<th class="px-2 py-2 font-medium">Rute</th>
								<th class="px-2 py-2 font-medium">Jumlah</th>
								<th class="px-2 py-2"></th>
							</tr>
						</thead>
						<tbody class="divide-y">
							{#each items as i, n (n)}
								<tr>
									<td class="px-2 py-2 font-medium">{i.drug_name}</td>
									<td class="px-2 py-2">{i.dose}</td>
									<td class="px-2 py-2">
										{i.frequency}
										{#if i.instructions}
											<span class="block text-xs text-muted-foreground">{i.instructions}</span>
										{/if}
									</td>
									<td class="px-2 py-2">{t(`route.${i.route}`)}</td>
									<td class="px-2 py-2 tabular-nums">{Number(i.quantity)}</td>
									<td class="px-2 py-2 text-right whitespace-nowrap">
										{#if rxEditable && can.rx}
											<Button size="sm" variant="ghost" onclick={() => openDrug(n)}>Ubah</Button>
											<Button size="sm" variant="ghost" onclick={() => removeDrug(n)}>Hapus</Button>
										{/if}
									</td>
								</tr>
							{:else}
								<tr>
									<td colspan="6" class="px-2 py-4 text-center text-muted-foreground">
										Belum ada obat.
									</td>
								</tr>
							{/each}
						</tbody>
					</table>
				</div>
				{#if rxEditable && can.rx}
					<div class="grid gap-3 sm:grid-cols-2 sm:items-end">
						<div>
							<Button size="sm" variant="outline" onclick={() => openDrug(null)}>
								Tambah obat
							</Button>
						</div>
						<Field label="Catatan resep" id="rx_note">
							<Input id="rx_note" bind:value={rxNote} oninput={() => (rxDirty = true)} />
						</Field>
					</div>
					{#if rec.inpatient}
						<div class="flex flex-wrap items-center gap-3">
							<Button loading={busy} disabled={items.length === 0} onclick={submitPrescription}>
								Kirim resep ke farmasi
							</Button>
							<span class="text-sm text-muted-foreground">
								Resep berikutnya ditulis sebagai resep baru.
							</span>
						</div>
					{/if}
				{/if}
				{#if earlierRx.length > 0}
					<div class="grid gap-2 border-t pt-3">
						<h3 class="text-sm font-semibold">Resep sebelumnya</h3>
						<ul class="grid gap-2 text-sm">
							{#each earlierRx as r (r.id)}
								<li class="rounded-md border p-2">
									<span class="flex flex-wrap items-center justify-between gap-2">
										<span class="text-muted-foreground">
											{r.submitted_at
												? formatDateTime(r.submitted_at)
												: formatDateTime(r.created_at)}
										</span>
										<Badge>{t(`prescription.status.${r.status}`)}</Badge>
									</span>
									<span class="block">
										{r.items.map((i) => `${i.drug_name} ${i.dose} ${i.frequency}`).join('; ')}
									</span>
								</li>
							{/each}
						</ul>
					</div>
				{/if}
			</section>

			{#if rec.editable && can.note}
				<div
					class="sticky bottom-0 flex flex-wrap items-center justify-between gap-3 rounded-xl border bg-card p-4 shadow-sm"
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
				</div>
			{/if}
		</div>

		<aside class="grid min-w-64 flex-[1_1_300px] gap-4">
			<Card title="Catatan yang sudah ditandatangani">
				<ul class="grid gap-3 text-sm">
					{#each signed as n (n.id)}
						<li class="grid gap-1 rounded-lg border p-3 {n.replaced_by ? 'opacity-60' : ''}">
							<p class="text-xs text-muted-foreground">
								{n.author_name}{n.author_profession
									? ` · ${t(`practitioner.${n.author_profession}`)}`
									: ''}
								· {n.signed_at ? formatDateTime(n.signed_at) : ''}
							</p>
							{#if n.correction_reason}
								<p class="text-xs">Perbaikan: {n.correction_reason}</p>
							{/if}
							{#each [['S', n.subjective], ['O', n.objective], ['A', n.assessment], ['P', n.plan]] as [k, v] (k)}
								{#if v}<p class={n.replaced_by ? 'line-through' : ''}>
										<strong>{k}</strong>
										{v}
									</p>{/if}
							{/each}
							{#if n.is_mine && !n.replaced_by && can.note}
								<Button size="sm" variant="ghost" onclick={() => startCorrection(n)}>
									Perbaiki
								</Button>
							{/if}
						</li>
					{:else}
						<li class="text-muted-foreground">Belum ada.</li>
					{/each}
				</ul>
			</Card>

			{#if session.can('lab.order.read')}
				<LabOrders visitId={visit_id} {open} />
			{/if}
			{#if session.can('radiology.order.read')}
				<RadiologyOrders visitId={visit_id} {open} />
			{/if}
			{#if rec?.visit.payer === 'bpjs'}
				<BpjsVisit visitId={visit_id} />
			{/if}

			<Card title="Alergi">
				<ul class="grid gap-1 text-sm">
					{#each rec.allergies as a (a.id)}
						<li>
							<span class="font-semibold">{a.substance}</span>
							{#if a.reaction}<span class="text-muted-foreground">· {a.reaction}</span>{/if}
						</li>
					{:else}
						<li class="text-muted-foreground">Tidak ada alergi tercatat.</li>
					{/each}
				</ul>
				{#if can.allergy}
					<div>
						<Button size="sm" variant="outline" onclick={openAllergy}>Tambah alergi</Button>
					</div>
				{/if}
			</Card>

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

<Dialog
	open={dialog === 'diagnosis'}
	title="Tambah diagnosis"
	error={failure}
	onclose={() => {
		dialog = null;
		failure = null;
	}}
>
	<form class="grid gap-4" onsubmit={addDiagnosis}>
		{#if code}
			<p class="flex flex-wrap items-center justify-between gap-2 rounded-lg border px-3 py-2">
				<span><span class="font-mono font-semibold">{code.code}</span> {code.display}</span>
				<Button size="sm" variant="ghost" onclick={() => (code = null)}>Ganti</Button>
			</p>
		{:else}
			<CodeSearch
				inline
				id="icd10"
				label="Cari kode atau nama penyakit"
				search={searchIcd10}
				pick={(c) => (code = c)}
				key={(c) => c.code}
			>
				{#snippet item(c)}<span class="font-mono font-semibold">{c.code}</span>
					{c.display}{/snippet}
			</CodeSearch>
		{/if}
		<div class="grid gap-4 sm:grid-cols-2">
			<Field label="Jenis" id="dx_kind">
				<Select id="dx_kind" bind:value={kind} disabled={hasPrimary}>
					<option value="primary">Primer</option>
					<option value="secondary">Sekunder</option>
				</Select>
			</Field>
			<Field label="Kasus" id="dx_case">
				<Select id="dx_case" bind:value={caseStatus}>
					<option value="new">Kasus baru</option>
					<option value="old">Kasus lama</option>
				</Select>
			</Field>
		</div>
		<FormActions
			label="Tambah diagnosis"
			loading={busy}
			disabled={!code}
			oncancel={() => (dialog = null)}
		/>
	</form>
</Dialog>

<Dialog
	open={dialog === 'drug'}
	title={drugAt === null ? 'Tambah obat' : 'Ubah obat'}
	error={failure}
	onclose={() => {
		dialog = null;
		failure = null;
	}}
>
	<form class="grid gap-4" onsubmit={saveDrug}>
		{#if drug}
			<p class="flex flex-wrap items-center justify-between gap-2 rounded-lg border px-3 py-2">
				<span class="font-semibold">{drug.drug_name}</span>
				{#if drugAt === null}
					<Button size="sm" variant="ghost" onclick={() => (drug = null)}>Ganti</Button>
				{/if}
			</p>
			<div class="grid gap-4 sm:grid-cols-2">
				<Field label="Dosis" id="rx_dose"><Input id="rx_dose" bind:value={drug.dose} /></Field>
				<Field label="Aturan pakai" id="rx_frequency">
					<Input id="rx_frequency" bind:value={drug.frequency} placeholder="3 x 1, sesudah makan" />
				</Field>
				<Field label="Rute" id="rx_route">
					<Select id="rx_route" bind:value={drug.route}>
						{#each ['oral', 'topical', 'inhalation', 'ophthalmic', 'otic', 'nasal', 'rectal', 'vaginal', 'injection', 'other'] as r (r)}
							<option value={r}>{t(`route.${r}`)}</option>
						{/each}
					</Select>
				</Field>
				<Field label="Jumlah" id="rx_quantity">
					<Input id="rx_quantity" bind:value={drug.quantity} inputmode="decimal" />
				</Field>
			</div>
			<Field label="Petunjuk tambahan (opsional)" id="rx_instructions">
				<Input
					id="rx_instructions"
					bind:value={drug.instructions}
					placeholder="Habiskan, hentikan bila timbul ruam"
				/>
			</Field>
		{:else}
			<CodeSearch
				inline
				id="drug"
				label="Cari obat"
				search={searchDrugs}
				pick={pickDrug}
				key={(d) => d.id}
			>
				{#snippet item(d)}{d.name}
					{d.strength ?? ''}
					<span class="text-muted-foreground">· {t(`drug.form.${d.form}`)}</span>{/snippet}
			</CodeSearch>
		{/if}
		<FormActions
			label="Simpan obat"
			loading={busy}
			disabled={!drug || !drug.dose.trim() || !drug.frequency.trim() || !drug.quantity.trim()}
			oncancel={() => (dialog = null)}
		/>
	</form>
</Dialog>

<Dialog
	open={dialog === 'correction'}
	title="Perbaiki catatan"
	description="Catatan lama tetap tersimpan dan ditandai sudah diperbaiki. Hanya dalam 2 x 24 jam."
	size="lg"
	error={failure}
	onclose={() => {
		dialog = null;
		failure = null;
	}}
>
	<form class="grid gap-4" onsubmit={saveCorrection}>
		{#each [['subjective', 'S'], ['objective', 'O'], ['assessment', 'A'], ['plan', 'P']] as [k, label] (k)}
			<Field {label} id="c_{k}">
				<Textarea id="c_{k}" bind:value={correction[k as 'subjective']} rows={2} />
			</Field>
		{/each}
		<Field label="Alasan perbaikan" id="c_reason">
			<Input id="c_reason" bind:value={correction.reason} required />
		</Field>
		<FormActions oncancel={() => (dialog = null)} />
	</form>
</Dialog>

<Dialog
	open={dialog === 'remove'}
	title="Keluarkan {removing?.code ?? ''}"
	size="sm"
	error={failure}
	onclose={() => {
		dialog = null;
		failure = null;
	}}
>
	<form class="grid gap-4" onsubmit={remove}>
		<Field label="Alasan mengeluarkan" id="remove_reason">
			<Input id="remove_reason" bind:value={removeReason} />
		</Field>
		<FormActions
			label="Keluarkan"
			loading={busy}
			disabled={!removeReason.trim()}
			oncancel={() => (dialog = null)}
		/>
	</form>
</Dialog>

<Dialog
	open={dialog === 'allergy'}
	title="Tambah alergi"
	size="sm"
	error={failure}
	onclose={() => {
		dialog = null;
		failure = null;
	}}
>
	<form class="grid gap-4" onsubmit={addAllergy}>
		<Field label="Zat atau obat" id="allergy_substance">
			<Input id="allergy_substance" bind:value={allergy.substance} />
		</Field>
		<Field label="Reaksi" id="allergy_reaction">
			<Input id="allergy_reaction" bind:value={allergy.reaction} placeholder="Misalnya ruam" />
		</Field>
		<FormActions
			label="Tambah alergi"
			loading={busy}
			disabled={!allergy.substance.trim()}
			oncancel={() => (dialog = null)}
		/>
	</form>
</Dialog>
