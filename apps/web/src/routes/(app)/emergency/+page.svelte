<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Emergency department (IGD): arrivals, also of patients without identity,
     the board ordered by triage level, triage with vital signs, and the
     disposition that ends the visit. The examination itself is the usual
     medical record. -->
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
	import { formatTime, readNumber, sexShort } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';

	type Visit = Schemas['EmergencyVisit'];
	type Disposition = Schemas['Disposition'];
	const facility_id = session.facilityId!;
	const can = {
		arrive: session.can('emergency.arrival.register'),
		triage: session.can('emergency.triage.record'),
		dispose: session.can('emergency.disposition.record'),
		vitals: session.can('emr.vital.record'),
		record: session.can('emr.record.read')
	};
	const modes: Schemas['ArrivalMode'][] = ['walk_in', 'ambulance', 'referral', 'police', 'other'];
	const dispositions: Disposition[] = [
		'discharged',
		'admitted',
		'referred',
		'against_advice',
		'left_unseen',
		'died',
		'dead_on_arrival'
	];
	const levelTone = (l: number | null | undefined) =>
		l == null ? 'neutral' : l <= 2 ? 'danger' : l === 3 ? 'primary' : 'success';

	let units = $state<Schemas['Unit'][]>([]);
	let doctors = $state<Schemas['Employee'][]>([]);
	let unitId = $state('');
	let recent = $state(false);
	let board = $state<Visit[]>([]);
	let current = $state<Visit | null>(null);
	let failure = $state<string | null>(null);
	let busy = $state(false);
	let now = $state(Date.now());

	// Arrival.
	let dialog = $state<'arrive' | 'triage' | 'dispose' | null>(null);
	let known = $state(true);
	let q = $state('');
	let results = $state<Schemas['PatientSummary'][]>([]);
	let picked = $state<Schemas['PatientSummary'] | null>(null);
	const emptyArrival = {
		sex: 'unknown' as Schemas['Sex'],
		estimated_age: '',
		arrival_mode: 'walk_in' as Schemas['ArrivalMode'],
		referred_from: '',
		brought_by: '',
		case_kind: 'non_trauma' as Schemas['CaseKind'],
		chief_complaint: '',
		practitioner_id: '',
		payer: 'self_pay' as Schemas['Payer']
	};
	let arrival = $state({ ...emptyArrival });

	// Triage and disposition of the open visit.
	let triage = $state({ level: 0, note: '' });
	const emptyVitals = {
		systolic: '',
		diastolic: '',
		pulse: '',
		respiratory_rate: '',
		temperature: '',
		oxygen_saturation: ''
	};
	let vitals = $state({ ...emptyVitals });
	let dispo = $state({
		disposition: 'discharged' as Disposition,
		practitioner_id: '',
		destination: '',
		reason: '',
		time_of_death: '',
		note: ''
	});

	onMount(() => {
		(async () => {
			const [u, e] = await Promise.all([
				api.GET('/api/v1/facilities/{facility_id}/units', { params: { path: { facility_id } } }),
				api.GET('/api/v1/facilities/{facility_id}/employees', {
					params: { path: { facility_id }, query: {} }
				})
			]);
			units = (u.data?.items ?? []).filter((x) => x.kind === 'emergency' && x.is_active);
			unitId = units[0]?.id ?? '';
			doctors = (e.data?.items ?? []).filter(
				(x) =>
					x.is_active &&
					(x.practitioner_kind === 'doctor' ||
						x.practitioner_kind === 'specialist' ||
						x.practitioner_kind === 'dentist')
			);
			if (u.error) failure = errorText(u.error);
		})();
		const tick = setInterval(() => (now = Date.now()), 30_000);
		return () => clearInterval(tick);
	});

	async function loadBoard() {
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/emergency/board', {
			params: { path: { facility_id }, query: { unit_id: unitId || undefined, recent } }
		});
		if (data) board = data.items;
		else failure = errorText(error);
	}
	$effect(() => {
		void unitId;
		void recent;
		loadBoard();
		const timer = setInterval(loadBoard, 30_000);
		return () => clearInterval(timer);
	});

	function openDialog(which: NonNullable<typeof dialog>) {
		failure = null;
		// Nothing typed for one patient may carry over to the next.
		if (which === 'arrive') {
			known = true;
			q = '';
			results = [];
			picked = null;
			arrival = { ...emptyArrival };
		} else if (current) take(current);
		dialog = which;
	}

	function minutesSince(iso: string) {
		return Math.max(0, Math.floor((now - new Date(iso).getTime()) / 60_000));
	}

	function take(v: Visit) {
		current = v;
		triage = { level: v.triage_level ?? 0, note: '' };
		vitals = { ...emptyVitals };
		dispo = {
			disposition: 'discharged',
			practitioner_id: v.visit.practitioner_id ?? '',
			destination: '',
			reason: '',
			time_of_death: '',
			note: ''
		};
	}

	async function open(visit_id: string) {
		const res = await api.GET('/api/v1/facilities/{facility_id}/emergency/visits/{visit_id}', {
			params: { path: { facility_id, visit_id } }
		});
		if (res.data) take(res.data);
		else failure = errorText(res.error);
	}

	async function search(e: Event) {
		e.preventDefault();
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/patients', {
			params: { path: { facility_id }, query: { q } }
		});
		if (data) results = data.items;
		else failure = errorText(error);
	}

	async function arrive(e: SubmitEvent) {
		e.preventDefault();
		const age = readNumber(arrival.estimated_age);
		if (!known && (age === undefined || !Number.isInteger(age))) {
			failure = 'Isi perkiraan umur dalam tahun, dengan angka bulat.';
			return;
		}
		busy = true;
		const { data, error } = await api.POST('/api/v1/facilities/{facility_id}/emergency/arrivals', {
			params: { path: { facility_id } },
			body: {
				unit_id: unitId,
				patient_id: known ? picked?.id : undefined,
				unidentified: known ? undefined : { sex: arrival.sex, estimated_age: age! },
				arrival_mode: arrival.arrival_mode,
				referred_from: arrival.referred_from || undefined,
				brought_by: arrival.brought_by || undefined,
				case_kind: arrival.case_kind,
				chief_complaint: arrival.chief_complaint,
				practitioner_id: arrival.practitioner_id || undefined,
				payer: arrival.payer
			}
		});
		busy = false;
		if (data) {
			failure = null;
			dialog = null;
			take(data);
			await loadBoard();
		} else failure = errorText(error);
	}

	async function saveTriage(e: SubmitEvent) {
		e.preventDefault();
		if (!current) return;
		if (Object.values(vitals).some((v) => Number.isNaN(readNumber(v)))) {
			failure = 'Isi tanda vital dengan angka.';
			return;
		}
		busy = true;
		const visit_id = current.visit.id;
		const measured = Object.values(vitals).some((v) => v.trim() !== '');
		if (measured && can.vitals) {
			const { error } = await api.POST(
				'/api/v1/facilities/{facility_id}/visits/{visit_id}/vitals',
				{
					params: { path: { facility_id, visit_id } },
					body: {
						systolic: readNumber(vitals.systolic),
						diastolic: readNumber(vitals.diastolic),
						pulse: readNumber(vitals.pulse),
						respiratory_rate: readNumber(vitals.respiratory_rate),
						temperature: vitals.temperature.trim()
							? vitals.temperature.replace(',', '.')
							: undefined,
						oxygen_saturation: readNumber(vitals.oxygen_saturation)
					}
				}
			);
			if (error) {
				busy = false;
				failure = errorText(error);
				return;
			}
		}
		const { data, error } = await api.POST(
			'/api/v1/facilities/{facility_id}/emergency/visits/{visit_id}/triage',
			{
				params: { path: { facility_id, visit_id } },
				body: { level: triage.level, note: triage.note || undefined }
			}
		);
		busy = false;
		if (data) {
			failure = null;
			dialog = null;
			take(data);
			await loadBoard();
		} else failure = errorText(error);
	}

	async function saveDisposition(e: SubmitEvent) {
		e.preventDefault();
		if (!current) return;
		busy = true;
		const { data, error } = await api.POST(
			'/api/v1/facilities/{facility_id}/emergency/visits/{visit_id}/disposition',
			{
				params: { path: { facility_id, visit_id: current.visit.id } },
				body: {
					disposition: dispo.disposition,
					practitioner_id: dispo.practitioner_id || undefined,
					destination: dispo.destination || undefined,
					reason: dispo.reason || undefined,
					time_of_death: dispo.time_of_death
						? new Date(dispo.time_of_death).toISOString()
						: undefined,
					note: dispo.note || undefined
				}
			}
		);
		busy = false;
		if (data) {
			failure = null;
			dialog = null;
			take(data);
			await loadBoard();
		} else failure = errorText(error);
	}
</script>

<div class="flex flex-wrap items-end justify-between gap-4">
	<div>
		<h1 class="text-2xl font-extrabold">{t('nav.emergency')}</h1>
		<p class="text-sm text-muted-foreground">
			Pasien diurutkan dari level triase paling gawat, lalu waktu datang.
		</p>
	</div>
	<div class="flex flex-wrap items-end gap-3">
		{#if units.length > 1}
			<Field label="Unit" id="unit">
				<Select id="unit" bind:value={unitId}>
					{#each units as u (u.id)}<option value={u.id}>{u.name}</option>{/each}
				</Select>
			</Field>
		{/if}
		<Button size="sm" variant={recent ? 'default' : 'outline'} onclick={() => (recent = !recent)}>
			Termasuk yang keluar 24 jam terakhir
		</Button>
		{#if can.arrive && unitId}
			<Button size="sm" onclick={() => openDialog('arrive')}>Pasien datang</Button>
		{/if}
	</div>
</div>

<FormError message={dialog ? null : failure} />

{#if units.length === 0}
	<Card>
		<p class="text-sm text-muted-foreground">
			Belum ada unit gawat darurat. Tambahkan unit berjenis IGD di menu Unit.
		</p>
	</Card>
{/if}

<div class="flex flex-wrap items-start gap-4">
	<Card class="min-w-72 flex-[1_1_320px]">
		<ul class="grid gap-1">
			{#each board as v (v.visit.id)}
				<li>
					<button
						class="grid w-full gap-0.5 rounded-md px-3 py-2 text-left text-sm hover:bg-muted {current
							?.visit.id === v.visit.id
							? 'bg-secondary'
							: ''}"
						onclick={() => open(v.visit.id)}
					>
						<span class="flex items-center justify-between gap-2">
							<span class="font-semibold">{v.visit.patient_name}</span>
							<Badge tone={levelTone(v.triage_level)}>
								{v.triage_level
									? `${v.triage_level} ${t(`emergency.triage.${v.triage_level}`)}`
									: 'Belum triase'}
							</Badge>
						</span>
						<span class="text-xs text-muted-foreground">
							{v.visit.queue_code} · datang {formatTime(v.arrived_at)} · {minutesSince(
								v.arrived_at
							)} menit
						</span>
						<span class="truncate text-xs">{v.chief_complaint}</span>
						{#if v.disposition}
							<span class="text-xs">{t(`emergency.disposition.${v.disposition}`)}</span>
						{:else if v.overdue}
							<span class="text-xs font-semibold text-destructive">Melewati target waktu</span>
						{/if}
					</button>
				</li>
			{:else}
				<li class="px-3 py-6 text-center text-sm text-muted-foreground">
					Tidak ada pasien di IGD.
				</li>
			{/each}
		</ul>
	</Card>

	<section class="grid min-w-0 flex-[3_1_520px] gap-4">
		{#if current}
			<Card>
				<div class="flex flex-wrap items-start justify-between gap-3">
					<div>
						<p class="text-lg font-bold">{current.visit.patient_name}</p>
						<p class="text-sm text-muted-foreground">
							No. RM {current.visit.mrn} · {sexShort(current.visit.sex)} · {current.visit.age_years} tahun
							· {current.visit.queue_code}
						</p>
						<p class="mt-1 text-sm">
							{t(`emergency.mode.${current.arrival_mode}`)} · {t(
								`emergency.case.${current.case_kind}`
							)} · datang {formatDateTime(current.arrived_at)}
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
							<Button
								variant={current.triage_level ? 'outline' : 'default'}
								onclick={() => openDialog('triage')}
							>
								{current.triage_level ? 'Triase ulang' : 'Isi triase'}
							</Button>
						{/if}
						{#if can.dispose}
							<Button
								variant={current.triage_level ? 'default' : 'outline'}
								onclick={() => openDialog('dispose')}
							>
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
		{:else}
			<Card>
				<p class="text-sm text-muted-foreground">Pilih pasien di daftar.</p>
			</Card>
		{/if}
	</section>
</div>

<Dialog
	open={dialog === 'arrive'}
	title="Pasien datang"
	size="lg"
	error={failure}
	onclose={() => {
		dialog = null;
		failure = null;
	}}
>
	<form class="grid gap-3" onsubmit={arrive}>
		<div class="flex flex-wrap gap-1.5" role="group" aria-label="Identitas pasien">
			<Button size="sm" variant={known ? 'default' : 'outline'} onclick={() => (known = true)}>
				Pasien terdaftar
			</Button>
			<Button size="sm" variant={known ? 'outline' : 'default'} onclick={() => (known = false)}>
				Tanpa identitas
			</Button>
		</div>
		{#if known}
			{#if picked}
				<p class="text-sm">
					<strong>{picked.full_name}</strong> · No. RM {picked.mrn}
					<Button size="sm" variant="link" onclick={() => (picked = null)}>Ganti</Button>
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
								onclick={() => (picked = r)}
							>
								<strong>{r.full_name}</strong> · {r.mrn} · {sexShort(r.sex)}
							</button>
						</li>
					{/each}
				</ul>
			{/if}
		{:else}
			<p class="text-sm text-muted-foreground">
				Pasien mendapat No. RM sekarang. Lengkapi identitasnya di halaman pasien setelah diketahui.
			</p>
			<div class="grid gap-3 sm:grid-cols-2">
				<Field label="Jenis kelamin" id="sex">
					<Select id="sex" bind:value={arrival.sex}>
						<option value="male">Laki-laki</option>
						<option value="female">Perempuan</option>
						<option value="unknown">Tidak diketahui</option>
					</Select>
				</Field>
				<Field label="Perkiraan umur (tahun)" id="age">
					<Input id="age" inputmode="numeric" bind:value={arrival.estimated_age} />
				</Field>
			</div>
		{/if}
		<div class="grid gap-3 sm:grid-cols-2">
			<Field label="Cara datang" id="mode">
				<Select id="mode" bind:value={arrival.arrival_mode}>
					{#each modes as m (m)}<option value={m}>{t(`emergency.mode.${m}`)}</option>{/each}
				</Select>
			</Field>
			<Field label="Kasus" id="case">
				<Select id="case" bind:value={arrival.case_kind}>
					<option value="non_trauma">{t('emergency.case.non_trauma')}</option>
					<option value="trauma">{t('emergency.case.trauma')}</option>
				</Select>
			</Field>
			{#if arrival.arrival_mode === 'referral'}
				<Field label="Faskes perujuk" id="from">
					<Input id="from" bind:value={arrival.referred_from} />
				</Field>
			{/if}
			<Field label="Diantar oleh (opsional)" id="brought">
				<Input id="brought" bind:value={arrival.brought_by} />
			</Field>
			<Field label="Penjamin" id="payer">
				<Select id="payer" bind:value={arrival.payer}>
					<option value="self_pay">{t('payer.self_pay')}</option>
					<option value="bpjs">{t('payer.bpjs')}</option>
				</Select>
			</Field>
			<Field label="Dokter jaga (opsional)" id="arrival-doctor">
				<Select id="arrival-doctor" bind:value={arrival.practitioner_id}>
					<option value="">Belum ditentukan</option>
					{#each doctors as d (d.id)}<option value={d.id}>{d.full_name}</option>{/each}
				</Select>
			</Field>
		</div>
		<Field label="Keluhan utama" id="complaint">
			<Textarea id="complaint" rows={2} bind:value={arrival.chief_complaint} />
		</Field>
		<FormActions
			label="Daftarkan"
			loading={busy}
			disabled={known && !picked}
			oncancel={() => (dialog = null)}
		/>
	</form>
</Dialog>

<Dialog
	open={dialog === 'triage'}
	title="Triase"
	description={current ? `${current.visit.patient_name} · No. RM ${current.visit.mrn}` : undefined}
	size="lg"
	error={failure}
	onclose={() => {
		dialog = null;
		failure = null;
	}}
>
	<form class="grid gap-3" onsubmit={saveTriage}>
		<div class="flex flex-wrap gap-1.5" role="group" aria-label="Level triase">
			{#each [1, 2, 3, 4, 5] as l (l)}
				<Button
					size="sm"
					variant={triage.level === l ? 'default' : 'outline'}
					onclick={() => (triage.level = l)}
				>
					{l}
					{t(`emergency.triage.${l}`)}
				</Button>
			{/each}
		</div>
		{#if can.vitals}
			<div class="grid gap-3 sm:grid-cols-3">
				<Field label="Sistolik (mmHg)" id="sys">
					<Input id="sys" inputmode="numeric" bind:value={vitals.systolic} />
				</Field>
				<Field label="Diastolik (mmHg)" id="dia">
					<Input id="dia" inputmode="numeric" bind:value={vitals.diastolic} />
				</Field>
				<Field label="Nadi (/menit)" id="pulse">
					<Input id="pulse" inputmode="numeric" bind:value={vitals.pulse} />
				</Field>
				<Field label="Napas (/menit)" id="rr">
					<Input id="rr" inputmode="numeric" bind:value={vitals.respiratory_rate} />
				</Field>
				<Field label="Suhu (°C)" id="temp">
					<Input id="temp" inputmode="decimal" bind:value={vitals.temperature} />
				</Field>
				<Field label="SpO₂ (%)" id="spo2">
					<Input id="spo2" inputmode="numeric" bind:value={vitals.oxygen_saturation} />
				</Field>
			</div>
		{/if}
		<Field label="Catatan (misalnya GCS, keadaan umum)" id="triage-note">
			<Textarea id="triage-note" rows={2} bind:value={triage.note} />
		</Field>
		<FormActions
			label="Simpan triase"
			loading={busy}
			disabled={triage.level === 0}
			oncancel={() => (dialog = null)}
		/>
	</form>
</Dialog>

<Dialog
	open={dialog === 'dispose'}
	title="Disposisi"
	description="Mengakhiri kunjungan IGD. Diagnosis utama diisi dulu di rekam medis, kecuali pasien pergi sebelum diperiksa atau meninggal sebelum tiba."
	size="lg"
	error={failure}
	onclose={() => {
		dialog = null;
		failure = null;
	}}
>
	<form class="grid gap-3" onsubmit={saveDisposition}>
		<div class="grid gap-3 sm:grid-cols-2">
			<Field label="Disposisi" id="dispo">
				<Select id="dispo" bind:value={dispo.disposition}>
					{#each dispositions as d (d)}
						<option value={d}>{t(`emergency.disposition.${d}`)}</option>
					{/each}
				</Select>
			</Field>
			{#if dispo.disposition !== 'left_unseen'}
				<Field label="Dokter penanggung jawab" id="dpjp">
					<Select id="dpjp" bind:value={dispo.practitioner_id}>
						<option value="">Pilih dokter</option>
						{#each doctors as d (d.id)}<option value={d.id}>{d.full_name}</option>{/each}
					</Select>
				</Field>
			{/if}
			{#if dispo.disposition === 'admitted' || dispo.disposition === 'referred'}
				<Field label={dispo.disposition === 'admitted' ? 'Ruang rawat' : 'Faskes tujuan'} id="dest">
					<Input id="dest" bind:value={dispo.destination} />
				</Field>
			{/if}
			{#if dispo.disposition === 'died' || dispo.disposition === 'dead_on_arrival'}
				<Field label="Waktu meninggal" id="tod">
					<Input id="tod" type="datetime-local" bind:value={dispo.time_of_death} />
				</Field>
			{/if}
		</div>
		{#if dispo.disposition === 'referred' || dispo.disposition === 'against_advice'}
			<Field label="Alasan" id="reason">
				<Textarea id="reason" rows={2} bind:value={dispo.reason} />
			</Field>
		{/if}
		<Field label="Catatan (opsional)" id="dispo-note">
			<Textarea id="dispo-note" rows={2} bind:value={dispo.note} />
		</Field>
		<FormActions label="Simpan disposisi" loading={busy} oncancel={() => (dialog = null)} />
	</form>
</Dialog>
