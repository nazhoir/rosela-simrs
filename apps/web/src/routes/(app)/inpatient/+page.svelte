<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Inpatient care: the bed board by ward and room, patients waiting for a
     bed from the emergency department, admission, moving between beds, the
     attending doctor (DPJP) and the discharge with its summary (resume
     medis). The record of the stay is the usual medical record. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatDateTime, t } from '@rosela/i18n';
	import { Badge, Button, Card, Dialog, Field, Input, Select, Textarea } from '@rosela/ui';
	import { onMount } from 'svelte';
	import { resolve } from '$app/paths';
	import { api } from '#lib/api.js';
	import BpjsVisit from '#lib/components/bpjs-visit.svelte';
	import FormActions from '#lib/components/form-actions.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import { sexShort } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';

	type BoardBed = Schemas['BoardBed'];
	type Admission = Schemas['Admission'];
	const facility_id = session.facilityId!;
	const can = {
		admit: session.can('inpatient.admission.manage'),
		discharge: session.can('inpatient.discharge.record'),
		surgery: session.can('surgery.booking.manage'),
		record: session.can('emr.record.read')
	};
	const kinds: Schemas['DischargeKind'][] = [
		'on_advice',
		'against_advice',
		'referred',
		'absconded',
		'died'
	];
	const conditions: Schemas['DischargeCondition'][] = [
		'recovered',
		'improved',
		'not_improved',
		'died'
	];
	const statusTone = (s: Schemas['BedStatus']) =>
		s === 'available' ? 'success' : s === 'occupied' ? 'primary' : 'neutral';

	let wards = $state<Schemas['Unit'][]>([]);
	let doctors = $state<Schemas['Employee'][]>([]);
	let wardId = $state('');
	let tab = $state<'board' | 'census'>('board');
	let recent = $state(false);
	let beds = $state<BoardBed[]>([]);
	let census = $state<Admission[]>([]);
	let pending = $state<Schemas['PendingAdmission'][]>([]);
	let availability = $state<Schemas['BedAvailability'][]>([]);
	let current = $state<Admission | null>(null);
	let failure = $state<string | null>(null);
	let busy = $state(false);

	// Admission form.
	let admitting = $state(false);
	let q = $state('');
	let results = $state<Schemas['PatientSummary'][]>([]);
	const emptyAdmission = {
		patient_id: '',
		patient_name: '',
		bed_id: '',
		attending_id: '',
		origin: 'direct' as Schemas['AdmissionOrigin'],
		origin_visit_id: '',
		payer: 'self_pay' as Schemas['Payer'],
		entitled_class: '' as Schemas['EntitledClass'] | '',
		admission_diagnosis: '',
		note: ''
	};
	let admission = $state({ ...emptyAdmission });

	// Actions on the open admission.
	let action = $state<'transfer' | 'attending' | 'discharge' | null>(null);
	/** The visit the texts below were typed for; they never carry over to another. */
	let typedFor = '';
	const emptyMove = { bed_id: '', reason: '' };
	let move = $state({ ...emptyMove });
	let attending = $state('');
	const emptyOut = {
		kind: 'on_advice' as Schemas['DischargeKind'],
		condition: 'improved' as Schemas['DischargeCondition'],
		time_of_death: '',
		referred_to: '',
		reason: '',
		hospital_course: '',
		instructions: '',
		follow_up: ''
	};
	let out = $state({ ...emptyOut });

	const freeBeds = $derived(beds.filter((b) => b.status === 'available'));
	const rooms = $derived.by(() => {
		const byRoom: Record<string, { name: string; unit: string; beds: BoardBed[] }> = {};
		for (const b of beds) {
			const r = (byRoom[b.room_id] ??= {
				name: `${b.room_name} · ${t(`care_class.${b.care_class}`)}`,
				unit: b.unit_name,
				beds: []
			});
			r.beds.push(b);
		}
		return Object.entries(byRoom);
	});
	const counts = $derived({
		available: beds.filter((b) => b.status === 'available').length,
		occupied: beds.filter((b) => b.status === 'occupied').length,
		other: beds.filter((b) => b.status === 'cleaning' || b.status === 'maintenance').length
	});

	onMount(async () => {
		const [u, e] = await Promise.all([
			api.GET('/api/v1/facilities/{facility_id}/units', { params: { path: { facility_id } } }),
			api.GET('/api/v1/facilities/{facility_id}/employees', {
				params: { path: { facility_id }, query: {} }
			})
		]);
		wards = (u.data?.items ?? []).filter((x) => x.kind === 'inpatient' && x.is_active);
		doctors = (e.data?.items ?? []).filter(
			(x) =>
				x.is_active &&
				(x.practitioner_kind === 'doctor' ||
					x.practitioner_kind === 'specialist' ||
					x.practitioner_kind === 'dentist')
		);
		if (u.error) failure = errorText(u.error);
	});

	async function reload() {
		const query = { unit_id: wardId || undefined, recent };
		const [b, c, p, av] = await Promise.all([
			api.GET('/api/v1/facilities/{facility_id}/inpatient/board', {
				params: { path: { facility_id }, query }
			}),
			api.GET('/api/v1/facilities/{facility_id}/inpatient/admissions', {
				params: { path: { facility_id }, query }
			}),
			api.GET('/api/v1/facilities/{facility_id}/inpatient/pending', {
				params: { path: { facility_id } }
			}),
			api.GET('/api/v1/facilities/{facility_id}/inpatient/availability', {
				params: { path: { facility_id } }
			})
		]);
		if (av.data) availability = av.data.items;
		if (b.data) beds = b.data.items;
		else failure = errorText(b.error);
		if (c.data) census = c.data.items;
		if (p.data) pending = p.data.items;
	}
	$effect(() => {
		void wardId;
		void recent;
		reload();
		const timer = setInterval(reload, 30_000);
		return () => clearInterval(timer);
	});

	async function open(visit_id: string) {
		const { data, error } = await api.GET(
			'/api/v1/facilities/{facility_id}/inpatient/admissions/{visit_id}',
			{ params: { path: { facility_id, visit_id } } }
		);
		if (data) {
			current = data;
			action = null;
			attending = data.attending_id;
		} else failure = errorText(error);
	}

	async function search(e: Event) {
		e.preventDefault();
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/patients', {
			params: { path: { facility_id }, query: { q } }
		});
		if (data) results = data.items;
		else failure = errorText(error);
	}

	function startAdmission() {
		failure = null;
		admission = { ...emptyAdmission };
		q = '';
		results = [];
		admitting = true;
	}

	function startAction(which: NonNullable<typeof action>) {
		failure = null;
		attending = current?.attending_id ?? '';
		if (current && typedFor !== current.visit.id) {
			typedFor = current.visit.id;
			move = { ...emptyMove };
			out = { ...emptyOut };
		}
		action = which;
	}

	function fromEmergency(p: Schemas['PendingAdmission']) {
		failure = null;
		admitting = true;
		admission = {
			...emptyAdmission,
			patient_id: p.patient_id,
			patient_name: `${p.patient_name} · No. RM ${p.mrn}`,
			origin: 'emergency',
			origin_visit_id: p.visit_id,
			attending_id: p.practitioner_id ?? '',
			payer: p.payer,
			admission_diagnosis: p.diagnosis ?? ''
		};
	}

	async function admit(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const { data, error } = await api.POST(
			'/api/v1/facilities/{facility_id}/inpatient/admissions',
			{
				params: { path: { facility_id } },
				body: {
					patient_id: admission.patient_id,
					bed_id: admission.bed_id,
					attending_id: admission.attending_id,
					origin: admission.origin,
					origin_visit_id: admission.origin_visit_id || undefined,
					payer: admission.payer,
					entitled_class: admission.entitled_class || undefined,
					admission_diagnosis: admission.admission_diagnosis,
					note: admission.note || undefined
				}
			}
		);
		busy = false;
		if (data) {
			failure = null;
			admitting = false;
			current = data;
			await reload();
		} else failure = errorText(error);
	}

	async function cleaned(b: BoardBed) {
		const { error } = await api.PUT('/api/v1/facilities/{facility_id}/inpatient/beds/{bed_id}', {
			params: { path: { facility_id, bed_id: b.bed_id } },
			body: { status: 'available' }
		});
		if (error) failure = errorText(error);
		await reload();
	}

	async function act(e: SubmitEvent) {
		e.preventDefault();
		if (!current) return;
		busy = true;
		const path = { facility_id, visit_id: current.visit.id };
		const res =
			action === 'transfer'
				? await api.POST(
						'/api/v1/facilities/{facility_id}/inpatient/admissions/{visit_id}/transfer',
						{ params: { path }, body: move }
					)
				: action === 'attending'
					? await api.PUT(
							'/api/v1/facilities/{facility_id}/inpatient/admissions/{visit_id}/attending',
							{ params: { path }, body: { attending_id: attending } }
						)
					: await api.POST(
							'/api/v1/facilities/{facility_id}/inpatient/admissions/{visit_id}/discharge',
							{
								params: { path },
								body: {
									kind: out.kind,
									condition: out.condition,
									time_of_death: out.time_of_death
										? new Date(out.time_of_death).toISOString()
										: undefined,
									referred_to: out.referred_to || undefined,
									reason: out.reason || undefined,
									hospital_course: out.hospital_course,
									instructions: out.instructions || undefined,
									follow_up: out.follow_up || undefined
								}
							}
						);
		busy = false;
		if (res.data) {
			failure = null;
			current = res.data;
			action = null;
			typedFor = '';
			await reload();
		} else failure = errorText(res.error);
	}
</script>

<div class="flex flex-wrap items-end justify-between gap-4">
	<div>
		<h1 class="text-2xl font-extrabold">{t('nav.inpatient')}</h1>
		<p class="text-sm text-muted-foreground">
			{counts.occupied} terisi · {counts.available} kosong · {counts.other} dibersihkan atau tidak dipakai
		</p>
	</div>
	<div class="flex flex-wrap items-end gap-3">
		{#if wards.length > 1}
			<Field label="Bangsal" id="ward">
				<Select id="ward" bind:value={wardId}>
					<option value="">Semua bangsal</option>
					{#each wards as w (w.id)}<option value={w.id}>{w.name}</option>{/each}
				</Select>
			</Field>
		{/if}
		<div class="flex gap-1.5" role="group" aria-label="Tampilan">
			<Button
				size="sm"
				variant={tab === 'board' ? 'default' : 'outline'}
				onclick={() => (tab = 'board')}
			>
				Peta tempat tidur
			</Button>
			<Button
				size="sm"
				variant={tab === 'census' ? 'default' : 'outline'}
				onclick={() => (tab = 'census')}
			>
				Daftar pasien
			</Button>
		</div>
		{#if can.admit}
			<Button size="sm" onclick={startAdmission}>Pasien masuk</Button>
		{/if}
	</div>
</div>

<FormError message={admitting || action ? null : failure} />

{#if availability.length > 0}
	<ul class="flex flex-wrap gap-2" aria-label="Tempat tidur kosong per kelas">
		{#each availability as a (a.care_class)}
			<li class="rounded-lg border bg-card px-3 py-2 text-sm">
				<span class="font-semibold">{t(`care_class.${a.care_class}`)}</span>
				<span class="tabular-nums"> · {a.available} kosong dari {a.capacity}</span>
			</li>
		{/each}
	</ul>
{/if}

{#if wards.length === 0}
	<Card>
		<p class="text-sm text-muted-foreground">
			Belum ada bangsal. Tambahkan unit berjenis Rawat inap di menu Unit, lalu kamar dan tempat
			tidurnya di menu Kamar dan tempat tidur.
		</p>
	</Card>
{/if}

{#if pending.length > 0}
	<Card
		title="Menunggu kamar dari IGD"
		description="Dokter IGD memutuskan rawat inap; pasien belum mendapat tempat tidur."
	>
		<ul class="grid gap-1 text-sm">
			{#each pending as p (p.visit_id)}
				<li
					class="flex flex-wrap items-center justify-between gap-2 rounded-md px-2 py-1.5 hover:bg-muted"
				>
					<span>
						<strong>{p.patient_name}</strong> · {p.mrn} · {sexShort(p.sex)}
						{#if p.destination}· tujuan {p.destination}{/if}
						{#if p.diagnosis}<span class="block text-xs text-muted-foreground">
								{p.diagnosis}
							</span>{/if}
					</span>
					<span class="flex items-center gap-2">
						<span class="text-xs text-muted-foreground">{formatDateTime(p.disposition_at)}</span>
						{#if can.admit}
							<Button size="sm" variant="outline" onclick={() => fromEmergency(p)}>Terima</Button>
						{/if}
					</span>
				</li>
			{/each}
		</ul>
	</Card>
{/if}

<div class="flex flex-wrap items-start gap-4">
	<section class="grid min-w-72 flex-[2_1_420px] gap-4">
		{#if tab === 'board'}
			{#each rooms as [roomId, r] (roomId)}
				<Card>
					<div class="mb-2 flex items-baseline justify-between gap-2">
						<p class="font-semibold">{r.name}</p>
						<p class="text-xs text-muted-foreground">{r.unit}</p>
					</div>
					<ul class="grid grid-cols-[repeat(auto-fill,minmax(150px,1fr))] gap-2">
						{#each r.beds as b (b.bed_id)}
							<li>
								{#if b.occupant}
									<button
										class="grid w-full gap-0.5 rounded-lg border border-primary/40 bg-primary/5 p-2 text-left text-sm hover:bg-primary/10 {current
											?.visit.id === b.occupant.visit_id
											? 'ring-2 ring-primary'
											: ''}"
										onclick={() => open(b.occupant!.visit_id)}
									>
										<span class="flex items-center justify-between">
											<span class="font-mono font-semibold">{b.bed_code}</span>
											<span class="text-xs text-muted-foreground">
												hari ke-{b.occupant.length_of_stay}
											</span>
										</span>
										<span class="truncate font-semibold">{b.occupant.patient_name}</span>
										<span class="truncate text-xs text-muted-foreground">
											{b.occupant.mrn} · {sexShort(b.occupant.sex)} · {b.occupant.attending_name}
										</span>
									</button>
								{:else}
									<div class="grid gap-1 rounded-lg border p-2 text-sm">
										<span class="flex items-center justify-between">
											<span class="font-mono font-semibold">{b.bed_code}</span>
											<Badge tone={statusTone(b.status)}>{t(`bed.status.${b.status}`)}</Badge>
										</span>
										{#if b.status === 'cleaning' && can.admit}
											<Button size="sm" variant="outline" onclick={() => cleaned(b)}>
												Siap dipakai
											</Button>
										{/if}
									</div>
								{/if}
							</li>
						{/each}
					</ul>
				</Card>
			{:else}
				<Card><p class="text-sm text-muted-foreground">Belum ada tempat tidur.</p></Card>
			{/each}
		{:else}
			<Card>
				<div class="mb-2 flex justify-end">
					<Button
						size="sm"
						variant={recent ? 'default' : 'outline'}
						onclick={() => (recent = !recent)}
					>
						Termasuk yang pulang 7 hari terakhir
					</Button>
				</div>
				<ul class="grid gap-1">
					{#each census as a (a.visit.id)}
						<li>
							<button
								class="grid w-full gap-0.5 rounded-md px-3 py-2 text-left text-sm hover:bg-muted"
								onclick={() => open(a.visit.id)}
							>
								<span class="flex items-center justify-between gap-2">
									<span class="font-semibold">{a.visit.patient_name}</span>
									{#if a.discharge}
										<Badge>{t(`discharge.kind.${a.discharge.kind}`)}</Badge>
									{:else}
										<Badge tone="primary">hari ke-{a.length_of_stay}</Badge>
									{/if}
								</span>
								<span class="text-xs text-muted-foreground">
									{a.visit.unit_name}
									{a.room_name ? `· ${a.room_name} ${a.bed_code}` : ''} · {t(
										`care_class.${a.care_class}`
									)}
									· {a.attending_name}
								</span>
							</button>
						</li>
					{:else}
						<li class="px-3 py-6 text-center text-sm text-muted-foreground">Tidak ada pasien.</li>
					{/each}
				</ul>
			</Card>
		{/if}
	</section>

	<section class="grid min-w-0 flex-[3_1_480px] gap-4">
		{#if current}
			<Card>
				<div class="flex flex-wrap items-start justify-between gap-3">
					<div>
						<p class="text-lg font-bold">{current.visit.patient_name}</p>
						<p class="text-sm text-muted-foreground">
							No. RM {current.visit.mrn} · {sexShort(current.visit.sex)} · {current.visit.age_years} tahun
							· {t(`payer.${current.visit.payer}`)}
						</p>
						<p class="mt-1 text-sm">
							{current.visit.unit_name}
							{current.room_name ? `· ${current.room_name} ${current.bed_code}` : ''} · {t(
								`care_class.${current.care_class}`
							)}
							{current.entitled_class ? `(hak ${t(`care_class.${current.entitled_class}`)})` : ''}
						</p>
						<p class="text-sm">
							Masuk {formatDateTime(current.admitted_at)} · {t(
								`admission.origin.${current.origin}`
							)}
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
							<Button size="sm" variant="outline" onclick={() => startAction('transfer')}>
								Pindah tempat tidur
							</Button>
							<Button size="sm" variant="outline" onclick={() => startAction('attending')}>
								Ganti DPJP
							</Button>
						{/if}
						<a
							class="inline-flex h-8 items-center rounded-md border px-3 text-sm font-medium hover:bg-muted"
							href="{resolve('/(app)/nutrition')}?visit={current.visit.id}"
						>
							Diet dan gizi
						</a>
						{#if can.surgery}
							<a
								class="inline-flex h-8 items-center rounded-md border px-3 text-sm font-medium hover:bg-muted"
								href="{resolve('/(app)/surgery')}?visit={current.visit.id}"
							>
								Jadwalkan operasi
							</a>
						{/if}
						{#if can.discharge}
							<Button size="sm" onclick={() => startAction('discharge')}>Pulangkan</Button>
						{/if}
					</div>
				{/if}
			</Card>

			{#if current.visit.payer === 'bpjs'}
				<BpjsVisit visitId={current.visit.id} inpatient />
			{/if}

			{#if current.discharge}
				<Card title="Resume medis">
					<dl class="grid gap-1 text-sm sm:grid-cols-[12rem_1fr]">
						<dt class="text-muted-foreground">Pulang</dt>
						<dd>
							{formatDateTime(current.discharge.discharged_at)} · {current.discharge
								.discharged_by_name}
						</dd>
						<dt class="text-muted-foreground">Cara keluar</dt>
						<dd>
							{t(`discharge.kind.${current.discharge.kind}`)}
							{current.discharge.referred_to ? `· ${current.discharge.referred_to}` : ''}
						</dd>
						<dt class="text-muted-foreground">Keadaan keluar</dt>
						<dd>{t(`discharge.condition.${current.discharge.condition}`)}</dd>
						{#if current.discharge.time_of_death}
							<dt class="text-muted-foreground">Waktu meninggal</dt>
							<dd>{formatDateTime(current.discharge.time_of_death)}</dd>
						{/if}
						{#if current.discharge.reason}
							<dt class="text-muted-foreground">Alasan</dt>
							<dd>{current.discharge.reason}</dd>
						{/if}
						<dt class="text-muted-foreground">Ringkasan perawatan</dt>
						<dd class="whitespace-pre-line">{current.discharge.hospital_course}</dd>
						{#if current.discharge.instructions}
							<dt class="text-muted-foreground">Instruksi</dt>
							<dd class="whitespace-pre-line">{current.discharge.instructions}</dd>
						{/if}
						{#if current.discharge.follow_up}
							<dt class="text-muted-foreground">Kontrol</dt>
							<dd>{current.discharge.follow_up}</dd>
						{/if}
					</dl>
				</Card>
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
		{:else}
			<Card>
				<p class="text-sm text-muted-foreground">
					Pilih tempat tidur yang terisi atau pasien di daftar.
				</p>
			</Card>
		{/if}
	</section>
</div>

<Dialog
	bind:open={admitting}
	title="Pasien masuk rawat inap"
	size="lg"
	error={failure}
	onclose={() => (failure = null)}
>
	<form class="grid gap-3" onsubmit={admit}>
		{#if admission.patient_id}
			<p class="text-sm">
				<strong>{admission.patient_name}</strong>
				{#if admission.origin === 'emergency'}<Badge>
						{t('admission.origin.emergency')}
					</Badge>{/if}
				<Button
					size="sm"
					variant="link"
					onclick={() =>
						(admission = { ...admission, patient_id: '', origin: 'direct', origin_visit_id: '' })}
				>
					Ganti
				</Button>
			</p>
		{:else}
			<div class="flex flex-wrap items-end gap-2">
				<Field label="Nama, No. RM atau NIK" id="q">
					<Input
						id="q"
						bind:value={q}
						onkeydown={(e: KeyboardEvent) => e.key === 'Enter' && search(e)}
					/>
				</Field>
				<Button size="sm" variant="outline" onclick={search}>Cari</Button>
			</div>
			<ul class="grid gap-1">
				{#each results as r (r.id)}
					<li>
						<button
							type="button"
							class="w-full rounded-md px-3 py-2 text-left text-sm hover:bg-muted"
							onclick={() =>
								(admission = {
									...admission,
									patient_id: r.id,
									patient_name: `${r.full_name} · No. RM ${r.mrn}`
								})}
						>
							<strong>{r.full_name}</strong> · {r.mrn} · {sexShort(r.sex)}
						</button>
					</li>
				{/each}
			</ul>
		{/if}
		<div class="grid gap-3 sm:grid-cols-2">
			<Field label="Tempat tidur" id="bed">
				<Select id="bed" bind:value={admission.bed_id}>
					<option value="">Pilih tempat tidur kosong</option>
					{#each freeBeds as b (b.bed_id)}
						<option value={b.bed_id}>
							{b.unit_name} · {b.room_name}
							{b.bed_code} · {t(`care_class.${b.care_class}`)}
							{b.room_sex !== 'mixed' ? `· ${t(`room_sex.${b.room_sex}`)}` : ''}
						</option>
					{/each}
				</Select>
			</Field>
			<Field label="Dokter penanggung jawab (DPJP)" id="dpjp">
				<Select id="dpjp" bind:value={admission.attending_id}>
					<option value="">Pilih dokter</option>
					{#each doctors as d (d.id)}<option value={d.id}>{d.full_name}</option>{/each}
				</Select>
			</Field>
			{#if admission.origin !== 'emergency'}
				<Field label="Asal" id="origin">
					<Select id="origin" bind:value={admission.origin}>
						<option value="direct">{t('admission.origin.direct')}</option>
						<option value="outpatient">{t('admission.origin.outpatient')}</option>
					</Select>
				</Field>
			{/if}
			<Field label="Penjamin" id="payer">
				<Select id="payer" bind:value={admission.payer}>
					<option value="self_pay">{t('payer.self_pay')}</option>
					<option value="bpjs">{t('payer.bpjs')}</option>
				</Select>
			</Field>
			{#if admission.payer === 'bpjs'}
				<Field label="Hak kelas peserta" id="entitled">
					<Select id="entitled" bind:value={admission.entitled_class}>
						<option value="">Belum diketahui</option>
						{#each ['class_1', 'class_2', 'class_3'] as c (c)}
							<option value={c}>{t(`care_class.${c}`)}</option>
						{/each}
					</Select>
				</Field>
			{/if}
		</div>
		<Field label="Diagnosis masuk" id="adx">
			<Input id="adx" bind:value={admission.admission_diagnosis} />
		</Field>
		<Field label="Catatan (opsional)" id="anote">
			<Textarea id="anote" rows={2} bind:value={admission.note} />
		</Field>
		<FormActions
			label="Terima pasien"
			loading={busy}
			disabled={!admission.patient_id || !admission.bed_id || !admission.attending_id}
			oncancel={() => (admitting = false)}
		/>
	</form>
</Dialog>

<Dialog
	open={!!action}
	title={action === 'transfer'
		? 'Pindah tempat tidur'
		: action === 'attending'
			? 'Ganti DPJP'
			: 'Pulangkan pasien'}
	description={action === 'discharge'
		? 'Diagnosis utama diisi dulu di rekam medis. Resep draf terakhir ikut dikirim ke farmasi.'
		: current?.visit.patient_name}
	size={action === 'discharge' ? 'lg' : 'md'}
	error={failure}
	onclose={() => {
		action = null;
		failure = null;
	}}
>
	<form class="grid gap-3" onsubmit={act}>
		{#if action === 'transfer'}
			<Field label="Tempat tidur tujuan" id="to">
				<Select id="to" bind:value={move.bed_id}>
					<option value="">Pilih tempat tidur kosong</option>
					{#each freeBeds as b (b.bed_id)}
						<option value={b.bed_id}>
							{b.unit_name} · {b.room_name}
							{b.bed_code} · {t(`care_class.${b.care_class}`)}
						</option>
					{/each}
				</Select>
			</Field>
			<Field label="Alasan pindah" id="why">
				<Input id="why" bind:value={move.reason} />
			</Field>
		{:else if action === 'attending'}
			<Field label="DPJP baru" id="new-dpjp">
				<Select id="new-dpjp" bind:value={attending}>
					{#each doctors as d (d.id)}<option value={d.id}>{d.full_name}</option>{/each}
				</Select>
			</Field>
		{:else}
			<div class="grid gap-3 sm:grid-cols-2">
				<Field label="Cara keluar" id="kind">
					<Select id="kind" bind:value={out.kind}>
						{#each kinds as k (k)}<option value={k}>
								{t(`discharge.kind.${k}`)}
							</option>{/each}
					</Select>
				</Field>
				<Field label="Keadaan keluar" id="cond">
					<Select id="cond" bind:value={out.condition}>
						{#each conditions as c (c)}<option value={c}>
								{t(`discharge.condition.${c}`)}
							</option>{/each}
					</Select>
				</Field>
				{#if out.kind === 'referred'}
					<Field label="Faskes tujuan" id="ref">
						<Input id="ref" bind:value={out.referred_to} />
					</Field>
				{/if}
				{#if out.kind === 'died'}
					<Field label="Waktu meninggal" id="tod">
						<Input id="tod" type="datetime-local" bind:value={out.time_of_death} />
					</Field>
				{/if}
			</div>
			{#if out.kind === 'referred' || out.kind === 'against_advice'}
				<Field label="Alasan" id="reason">
					<Textarea id="reason" rows={2} bind:value={out.reason} />
				</Field>
			{/if}
			<Field label="Ringkasan perawatan" id="course">
				<Textarea id="course" rows={4} bind:value={out.hospital_course} />
			</Field>
			<Field label="Instruksi di rumah (opsional)" id="instr">
				<Textarea id="instr" rows={2} bind:value={out.instructions} />
			</Field>
			<Field label="Kontrol (opsional)" id="fu">
				<Input id="fu" placeholder="Poli penyakit dalam, 1 minggu" bind:value={out.follow_up} />
			</Field>
		{/if}
		<FormActions
			label={action === 'discharge' ? 'Pulangkan pasien' : t('action.save')}
			loading={busy}
			oncancel={() => (action = null)}
		/>
	</form>
</Dialog>
