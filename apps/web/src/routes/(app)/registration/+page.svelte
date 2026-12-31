<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Registration desk (approved design "Pendaftaran"): find a returning
     patient or register a new one, choose the polyclinic and the doctor's
     schedule of today, and hand out the queue number. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { patientForm } from '@rosela/forms';
	import { errorText, t } from '@rosela/i18n';
	import { Alert, Badge, Button, Card, Dialog, Field, Input, RadioGroup } from '@rosela/ui';
	import { onMount } from 'svelte';
	import { resolve } from '$app/paths';
	import { api } from '#lib/api.js';
	import BpjsVisit from '#lib/components/bpjs-visit.svelte';
	import InhealthVisit from '#lib/components/inhealth-visit.svelte';
	import FormActions from '#lib/components/form-actions.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import PatientForm, { emptyPatient } from '#lib/components/patient-form.svelte';
	import { device } from '#lib/device.js';
	import { validate } from '#lib/forms.js';
	import { cardLines, ticketLines } from '#lib/receipts.js';
	import { listenForScans } from '#lib/scanner.js';
	import { formatDate, sexShort } from '#lib/format.js';
	import { activeUnits } from '#lib/reference.js';
	import { session } from '#lib/session.svelte.js';

	const facility_id = session.facilityId!;
	let adding = $state(false);
	let creating = $state(false);

	// What earlier staff wanted whoever registers this patient to know.
	let note = $state<string | null>(null);
	/** An appointment for today: it holds the place, so it is used first. */
	let appointment = $state<Schemas['Appointment'] | null>(null);
	$effect(() => {
		note = null;
		appointment = null;
		if (!patient || patient.isNew) return;
		const patient_id = patient.id;
		api
			.GET('/api/v1/facilities/{facility_id}/appointments', {
				params: { path: { facility_id }, query: { q: patient.mrn } }
			})
			.then(({ data }) => {
				if (patient?.id === patient_id)
					appointment = data?.items.find((a) => a.status === 'booked') ?? null;
			});
		api
			.GET('/api/v1/facilities/{facility_id}/patients/{patient_id}/details', {
				params: { path: { facility_id, patient_id } }
			})
			.then(({ data }) => {
				if (patient?.id === patient_id) note = data?.note ?? null;
			});
	});

	// Returning patient search.
	let q = $state('');
	let birthDate = $state('');
	let results = $state<Schemas['PatientSummary'][] | null>(null);
	let searching = $state(false);

	// New patient.
	let form = $state(emptyPatient());
	let errors = $state<Record<string, string>>({});

	// Chosen patient and visit.
	let patient = $state<{ id: string; mrn: string; full_name: string; isNew: boolean } | null>(null);
	let units = $state<Schemas['Unit'][]>([]);
	let schedules = $state<Schemas['Schedule'][]>([]);
	let unitId = $state('');
	let scheduleId = $state('');
	let failure = $state<string | null>(null);
	let busy = $state(false);
	let ticket = $state<Schemas['Visit'] | null>(null);
	let payer = $state<Schemas['Payer']>('self_pay');
	const bpjsReady = session.can('bpjs.sep.manage');

	const unitSchedules = $derived(schedules.filter((s) => s.unit_id === unitId));
	const schedule = $derived(unitSchedules.find((s) => s.id === scheduleId) ?? null);
	const unit = $derived(units.find((u) => u.id === unitId) ?? null);

	onMount(async () => {
		const [u, s] = await Promise.all([
			activeUnits(facility_id, 'outpatient'),
			api.GET('/api/v1/facilities/{facility_id}/schedules', {
				params: { path: { facility_id }, query: { today: true } }
			})
		]);
		units = u.units;
		schedules = s.data?.items ?? [];
		if (u.error) failure = errorText(u.error);
	});

	$effect(() => {
		// A schedule belongs to one unit; pick the first open one of the unit.
		if (!unitSchedules.some((s) => s.id === scheduleId)) {
			scheduleId = unitSchedules.find((s) => !full(s))?.id ?? '';
		}
	});

	function full(s: Schemas['Schedule']) {
		return s.quota != null && s.booked >= s.quota;
	}

	async function search(e: SubmitEvent) {
		e.preventDefault();
		await runSearch();
	}

	// A scanned patient card (record number) or BPJS card fills the search.
	onMount(() =>
		listenForScans((text) => {
			if (ticket || adding) return;
			q = text;
			birthDate = '';
			runSearch();
		})
	);

	const facilityName = $derived(session.facility?.facility.name ?? 'Rosela-SIMRS');

	async function printTicket() {
		if (!ticket) return;
		try {
			await device.printReceipt(
				ticketLines({
					facility: facilityName,
					unit_name: ticket.unit_name,
					queue_code: ticket.queue_code,
					mrn: ticket.mrn,
					patient_name: ticket.patient_name,
					practitioner_name: ticket.practitioner_name,
					payer_label: t(`payer.${ticket.payer}`),
					date_label: formatDate(ticket.visit_date)
				})
			);
		} catch (e) {
			failure = `Tiket belum tercetak: ${String(e)}`;
		}
	}

	async function printCard() {
		if (!ticket) return;
		try {
			await device.printReceipt(cardLines(facilityName, ticket.mrn, ticket.patient_name));
		} catch (e) {
			failure = `Kartu belum tercetak: ${String(e)}`;
		}
	}

	async function runSearch() {
		failure = null;
		searching = true;
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/patients', {
			params: { path: { facility_id }, query: { q, birth_date: birthDate || undefined } }
		});
		searching = false;
		if (data) results = data.items;
		else failure = errorText(error);
	}

	function startPatient() {
		form = emptyPatient();
		errors = {};
		failure = null;
		adding = true;
	}

	async function createPatient(e: SubmitEvent) {
		e.preventDefault();
		failure = null;
		const v = validate(patientForm, form);
		errors = v.errors ?? {};
		if (!v.data) {
			failure = 'Periksa isian yang ditandai.';
			return;
		}
		creating = true;
		const { data, error } = await api.POST('/api/v1/facilities/{facility_id}/patients', {
			params: { path: { facility_id } },
			body: v.data
		});
		creating = false;
		if (!data) {
			failure = errorText(error);
			return;
		}
		patient = { id: data.id, mrn: data.mrn, full_name: data.full_name, isNew: true };
		results = null;
		adding = false;
	}

	async function register() {
		failure = null;
		if (!unitId) {
			failure = 'Pilih poli tujuan terlebih dahulu.';
			return;
		}
		if (!patient) {
			failure = 'Pilih pasien dari hasil pencarian, atau daftarkan pasien baru.';
			return;
		}
		busy = true;
		const { data, error } = await api.POST('/api/v1/facilities/{facility_id}/visits', {
			params: { path: { facility_id } },
			body: {
				patient_id: patient.id,
				unit_id: unitId,
				schedule_id: scheduleId || undefined,
				payer
			}
		});
		busy = false;
		if (data) {
			ticket = data;
			const s = schedules.find((x) => x.id === scheduleId);
			if (s) s.booked += 1;
		} else failure = errorText(error);
	}

	function reset() {
		ticket = null;
		payer = 'self_pay';
		patient = null;
		results = null;
		q = '';
		birthDate = '';
		failure = null;
	}
</script>

<div class="flex flex-wrap items-end justify-between gap-x-6 gap-y-3">
	<div class="grid gap-1">
		<p class="text-sm text-muted-foreground">Pendaftaran</p>
		<h1 class="text-3xl font-extrabold tracking-tight">Daftarkan pasien rawat jalan</h1>
	</div>
	{#if !ticket && session.can('patient.patient.manage')}
		<Button onclick={startPatient}>Pasien baru</Button>
	{/if}
</div>

{#if ticket}
	<FormError message={failure} />
	<Card class="max-w-xl print:ring-0" contentClass="grid gap-5">
		<div class="grid gap-1">
			<p class="text-sm text-muted-foreground">Nomor antrean {ticket.unit_name}</p>
			<p class="font-heading text-6xl font-extrabold tabular-nums text-primary">
				{ticket.queue_code}
			</p>
		</div>
		<dl class="grid grid-cols-[8rem_1fr] gap-y-2 text-sm">
			<dt class="text-muted-foreground">No. RM</dt>
			<dd class="font-mono">{ticket.mrn}</dd>
			<dt class="text-muted-foreground">Pasien</dt>
			<dd>{ticket.patient_name}</dd>
			<dt class="text-muted-foreground">Dokter</dt>
			<dd>{ticket.practitioner_name ?? '-'}</dd>
			<dt class="text-muted-foreground">Penjamin</dt>
			<dd>{t(`payer.${ticket.payer}`)}</dd>
			<dt class="text-muted-foreground">Tanggal</dt>
			<dd>{formatDate(ticket.visit_date)}</dd>
		</dl>
		<div class="flex flex-wrap gap-2 print:hidden">
			<Button onclick={printTicket}>Cetak tiket</Button>
			{#if device.isDesktop()}
				<Button variant="outline" onclick={printCard}>Cetak kartu berobat</Button>
			{/if}
			<Button variant="outline" onclick={reset}>Daftarkan pasien lain</Button>
		</div>
		<p class="text-sm text-muted-foreground print:hidden">
			Antrean langsung tampil di daftar kunjungan poli.
		</p>
	</Card>
	{#if ticket.payer === 'bpjs'}
		<div class="max-w-xl">
			<BpjsVisit visitId={ticket.id} />
		</div>
	{:else if ticket}
		<div class="max-w-xl">
			<InhealthVisit visitId={ticket.id} />
		</div>
	{/if}
{:else}
	<div class="flex flex-wrap items-start gap-4">
		<div class="grid min-w-0 flex-[999_1_560px] gap-4">
			<Card contentClass="grid gap-4">
				<h2 class="text-lg font-bold">Pasien</h2>
				{#if patient?.isNew}
					<p class="rounded-lg border border-primary bg-secondary/50 px-4 py-3" role="status">
						Pasien baru tersimpan: <strong>{patient.full_name}</strong> · No. RM
						<span class="font-mono">{patient.mrn}</span>
					</p>
				{/if}
				{#if note}<Alert role="status">{note}</Alert>{/if}
				{#if appointment}
					<Alert role="status">
						Pasien punya janji temu hari ini di {appointment.unit_name}{appointment.practitioner_name
							? ` dengan ${appointment.practitioner_name}`
							: ''}.
						<a class="text-primary underline" href={resolve('/(app)/appointments')}>
							Buka janji temu
						</a>
					</Alert>
				{/if}
				<form class="grid gap-3 sm:grid-cols-[1fr_12rem_auto] sm:items-end" onsubmit={search}>
					<Field label="No. RM, NIK atau nama" id="q">
						<Input id="q" bind:value={q} autocomplete="off" />
					</Field>
					<Field label="Tanggal lahir (opsional)" id="birth">
						<Input id="birth" type="date" bind:value={birthDate} />
					</Field>
					<Button type="submit" loading={searching}>{t('action.search')}</Button>
				</form>
				{#if results}
					{#if results.length === 0}
						<p class="text-sm text-muted-foreground">
							Pasien tidak ditemukan. Periksa ejaan, atau daftarkan sebagai pasien baru.
						</p>
					{:else}
						<ul class="grid gap-2" aria-label="Hasil pencarian">
							{#each results as r (r.id)}
								<li>
									<Button
										variant="outline"
										type="button"
										onclick={() =>
											(patient = { id: r.id, mrn: r.mrn, full_name: r.full_name, isNew: false })}
										aria-pressed={patient?.id === r.id}
										class="h-auto justify-stretch text-left font-normal whitespace-normal flex w-full flex-wrap items-center justify-between gap-2 rounded-lg border px-4 py-3 text-left hover:bg-muted {patient?.id ===
										r.id
											? 'border-primary bg-secondary/50'
											: ''}"
									>
										<span class="grid gap-0.5">
											<span class="font-semibold">{r.full_name}</span>
											<span class="text-sm text-muted-foreground">
												{r.mrn} · {sexShort(r.sex)} · lahir {formatDate(r.birth_date)}
												{#if r.nik_masked}· NIK {r.nik_masked}{/if}
											</span>
										</span>
										<span class="text-sm text-muted-foreground">{r.address ?? ''}</span>
									</Button>
								</li>
							{/each}
						</ul>
					{/if}
				{/if}
			</Card>

			<Card contentClass="grid gap-4">
				<h2 class="text-lg font-bold">Penjamin</h2>
				<div class="flex flex-wrap items-center gap-2" role="radiogroup" aria-label="Penjamin">
					{#each bpjsReady ? ['self_pay', 'bpjs'] : ['self_pay'] as m (m)}
						<Button
							variant={payer === m ? 'default' : 'outline'}
							role="radio"
							aria-checked={payer === m}
							onclick={() => (payer = m as Schemas['Payer'])}
						>
							{t(`payer.${m}`)}
						</Button>
					{/each}
				</div>
				{#if payer === 'bpjs'}
					<p class="text-sm text-muted-foreground">
						SEP dibuat sesudah nomor antrean keluar, dari rujukan atau surat kontrol pasien.
					</p>
				{/if}
			</Card>

			<Card contentClass="grid gap-4">
				<h2 class="text-lg font-bold">Tujuan kunjungan</h2>
				{#if units.length === 0}
					<p class="text-sm text-muted-foreground">
						Belum ada poli rawat jalan. Tambahkan unit dengan jenis rawat jalan di menu
						<a class="text-primary underline" href={resolve('/(app)/units')}>Unit</a>.
					</p>
				{:else}
					<div class="flex flex-wrap gap-2" role="radiogroup" aria-label="Poli">
						{#each units as u (u.id)}
							<Button
								variant={unitId === u.id ? 'secondary' : 'outline'}
								type="button"
								role="radio"
								aria-checked={unitId === u.id}
								onclick={() => (unitId = u.id)}
								class="h-11 rounded-md border px-4 text-sm font-semibold {unitId === u.id
									? 'border-primary bg-secondary text-secondary-foreground'
									: 'border-input bg-card hover:bg-muted'}"
							>
								{u.name}
							</Button>
						{/each}
					</div>
					{#if unitId}
						{#if unitSchedules.length === 0}
							<p class="text-sm text-muted-foreground">
								Tidak ada jadwal dokter di poli ini hari ini. Kunjungan tetap bisa didaftarkan tanpa
								dokter.
							</p>
						{:else}
							<RadioGroup.Root
								class="grid gap-2"
								name="schedule"
								aria-label="Jadwal dokter hari ini"
								bind:value={scheduleId}
							>
								{#each unitSchedules as s (s.id)}
									<label
										class="flex cursor-pointer flex-wrap items-center justify-between gap-2 rounded-lg border px-4 py-3 {scheduleId ===
										s.id
											? 'border-primary bg-secondary/50'
											: ''} {full(s) ? 'opacity-60' : ''}"
									>
										<span class="flex items-center gap-3">
											<RadioGroup.Item value={s.id} disabled={full(s)} />
											<span class="grid">
												<span class="font-semibold">{s.employee_name}</span>
												<span class="text-sm text-muted-foreground">
													Hari ini, {s.starts_at}–{s.ends_at}
												</span>
											</span>
										</span>
										{#if s.quota != null}
											<Badge tone={full(s) ? 'danger' : 'success'}>
												{full(s) ? 'Kuota penuh' : `Sisa ${s.quota - s.booked} kuota`}
											</Badge>
										{/if}
									</label>
								{/each}
							</RadioGroup.Root>
						{/if}
					{/if}
				{/if}
			</Card>
		</div>

		<Card class="sticky top-20 min-w-64 flex-[1_1_280px] self-start" contentClass="grid gap-4">
			<h2 class="text-lg font-bold">Ringkasan</h2>
			<dl class="grid gap-3 text-sm">
				<div class="grid gap-0.5">
					<dt class="text-muted-foreground">Pasien</dt>
					<dd class="font-semibold">
						{patient?.full_name ?? '-'}
					</dd>
				</div>
				<div class="grid gap-0.5">
					<dt class="text-muted-foreground">No. RM</dt>
					<dd class="font-mono">
						{patient?.mrn ?? '-'}
					</dd>
				</div>
				<div class="grid gap-0.5">
					<dt class="text-muted-foreground">Penjamin</dt>
					<dd>{t(`payer.${payer}`)}</dd>
				</div>
				<div class="grid gap-0.5">
					<dt class="text-muted-foreground">Poli</dt>
					<dd>{unit?.name ?? '-'}</dd>
				</div>
				<div class="grid gap-0.5">
					<dt class="text-muted-foreground">Dokter</dt>
					<dd>{schedule?.employee_name ?? '-'}</dd>
				</div>
			</dl>
			<FormError message={adding ? null : failure} />
			<Button onclick={register} loading={busy} disabled={!session.can('visit.visit.manage')}>
				Daftarkan kunjungan
			</Button>
			{#if patient}
				<a
					class="text-sm text-primary underline"
					href={resolve('/(app)/patients/[id]', { id: patient.id })}
				>
					Buka data pasien
				</a>
			{/if}
		</Card>
	</div>
{/if}

<Dialog
	bind:open={adding}
	title="Pasien baru"
	description="Nomor rekam medis dibuat saat disimpan."
	size="xl"
	error={failure}
	onclose={() => (failure = null)}
>
	<form class="grid gap-6" onsubmit={createPatient} novalidate>
		<PatientForm bind:value={form} {errors} />
		<FormActions label="Simpan pasien" loading={creating} oncancel={() => (adding = false)} />
	</form>
</Dialog>
