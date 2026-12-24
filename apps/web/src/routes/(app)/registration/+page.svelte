<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Registration desk (approved design "Pendaftaran"): find a returning
     patient or register a new one, choose the polyclinic and the doctor's
     schedule of today, and hand out the queue number. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { patientForm } from '@rosela/forms';
	import { errorText, t } from '@rosela/i18n';
	import { Badge, Button, Field, Input } from '@rosela/ui';
	import { onMount } from 'svelte';
	import { resolve } from '$app/paths';
	import { api } from '#lib/api.js';
	import BpjsVisit from '#lib/components/bpjs-visit.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import PatientForm, { emptyPatient } from '#lib/components/patient-form.svelte';
	import { device } from '#lib/device.js';
	import { validate } from '#lib/forms.js';
	import { cardLines, ticketLines } from '#lib/receipts.js';
	import { listenForScans } from '#lib/scanner.js';
	import { formatDate, sexShort } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';

	const facility_id = session.facilityId!;
	let mode = $state<'returning' | 'new'>('returning');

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
			api.GET('/api/v1/facilities/{facility_id}/units', { params: { path: { facility_id } } }),
			api.GET('/api/v1/facilities/{facility_id}/schedules', {
				params: { path: { facility_id }, query: { today: true } }
			})
		]);
		units = (u.data?.items ?? []).filter((x) => x.kind === 'outpatient' && x.is_active);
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
			if (ticket) return;
			mode = 'returning';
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

	async function createPatient(): Promise<boolean> {
		const v = validate(patientForm, form);
		errors = v.errors ?? {};
		if (!v.data) return false;
		const { data, error } = await api.POST('/api/v1/facilities/{facility_id}/patients', {
			params: { path: { facility_id } },
			body: v.data
		});
		if (!data) {
			failure = errorText(error);
			return false;
		}
		patient = { id: data.id, mrn: data.mrn, full_name: data.full_name, isNew: true };
		return true;
	}

	async function register() {
		failure = null;
		if (!unitId) {
			failure = 'Pilih poli tujuan terlebih dahulu.';
			return;
		}
		busy = true;
		if (!patient && mode === 'new' && !(await createPatient())) {
			busy = false;
			return;
		}
		if (!patient) {
			busy = false;
			failure = 'Pilih pasien dari hasil pencarian.';
			return;
		}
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
		form = emptyPatient();
		errors = {};
		failure = null;
	}
</script>

<div class="flex flex-wrap items-end justify-between gap-x-6 gap-y-3">
	<div class="grid gap-1">
		<p class="text-sm text-muted-foreground">
			Pendaftaran › {mode === 'new' ? 'Pasien baru' : 'Pasien lama'}
		</p>
		<h1 class="text-3xl font-extrabold tracking-tight">Daftarkan pasien rawat jalan</h1>
	</div>
	{#if !ticket}
		<div role="tablist" aria-label="Jenis pasien" class="flex rounded-lg bg-muted p-1">
			{#each [['returning', 'Pasien lama'], ['new', 'Pasien baru']] as [key, label] (key)}
				<button
					type="button"
					role="tab"
					aria-selected={mode === key}
					onclick={() => {
						mode = key as 'returning' | 'new';
						patient = null;
						failure = null;
					}}
					class="h-10 rounded-md px-4 text-sm font-semibold {mode === key
						? 'bg-card text-foreground shadow-sm'
						: 'text-muted-foreground'}"
				>
					{label}
				</button>
			{/each}
		</div>
	{/if}
</div>

{#if ticket}
	<FormError message={failure} />
	<section class="grid max-w-xl gap-5 rounded-xl border bg-card p-6 print:border-0">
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
	</section>
	{#if ticket.payer === 'bpjs'}
		<div class="max-w-xl">
			<BpjsVisit visitId={ticket.id} />
		</div>
	{/if}
{:else}
	<div class="flex flex-wrap items-start gap-4">
		<div class="grid min-w-0 flex-[999_1_560px] gap-4">
			{#if mode === 'returning'}
				<section class="grid gap-4 rounded-xl border bg-card p-5">
					<h2 class="text-lg font-bold">Cari pasien</h2>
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
										<button
											type="button"
											onclick={() =>
												(patient = { id: r.id, mrn: r.mrn, full_name: r.full_name, isNew: false })}
											aria-pressed={patient?.id === r.id}
											class="flex w-full flex-wrap items-center justify-between gap-2 rounded-lg border px-4 py-3 text-left hover:bg-muted {patient?.id ===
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
										</button>
									</li>
								{/each}
							</ul>
						{/if}
					{/if}
				</section>
			{:else}
				<PatientForm bind:value={form} {errors} />
			{/if}

			<section class="grid gap-4 rounded-xl border bg-card p-5">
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
			</section>

			<section class="grid gap-4 rounded-xl border bg-card p-5">
				<h2 class="text-lg font-bold">Tujuan kunjungan</h2>
				{#if units.length === 0}
					<p class="text-sm text-muted-foreground">
						Belum ada poli rawat jalan. Tambahkan unit dengan jenis rawat jalan di menu
						<a class="text-primary underline" href={resolve('/(app)/units')}>Unit</a>.
					</p>
				{:else}
					<div class="flex flex-wrap gap-2" role="radiogroup" aria-label="Poli">
						{#each units as u (u.id)}
							<button
								type="button"
								role="radio"
								aria-checked={unitId === u.id}
								onclick={() => (unitId = u.id)}
								class="h-11 rounded-md border px-4 text-sm font-semibold {unitId === u.id
									? 'border-primary bg-secondary text-secondary-foreground'
									: 'border-input bg-card hover:bg-muted'}"
							>
								{u.name}
							</button>
						{/each}
					</div>
					{#if unitId}
						{#if unitSchedules.length === 0}
							<p class="text-sm text-muted-foreground">
								Tidak ada jadwal dokter di poli ini hari ini. Kunjungan tetap bisa didaftarkan tanpa
								dokter.
							</p>
						{:else}
							<ul class="grid gap-2" aria-label="Jadwal dokter hari ini">
								{#each unitSchedules as s (s.id)}
									<li>
										<label
											class="flex cursor-pointer flex-wrap items-center justify-between gap-2 rounded-lg border px-4 py-3 {scheduleId ===
											s.id
												? 'border-primary bg-secondary/50'
												: ''} {full(s) ? 'opacity-60' : ''}"
										>
											<span class="flex items-center gap-3">
												<input
													type="radio"
													name="schedule"
													value={s.id}
													bind:group={scheduleId}
													disabled={full(s)}
													class="size-4.5 accent-primary"
												/>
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
									</li>
								{/each}
							</ul>
						{/if}
					{/if}
				{/if}
			</section>
		</div>

		<aside class="sticky top-4 grid min-w-64 flex-[1_1_280px] gap-4 rounded-xl border bg-card p-5">
			<h2 class="text-lg font-bold">Ringkasan</h2>
			<dl class="grid gap-3 text-sm">
				<div class="grid gap-0.5">
					<dt class="text-muted-foreground">Pasien</dt>
					<dd class="font-semibold">
						{patient?.full_name ?? (mode === 'new' ? form.full_name || '-' : '-')}
					</dd>
				</div>
				<div class="grid gap-0.5">
					<dt class="text-muted-foreground">No. RM</dt>
					<dd class="font-mono">
						{patient?.mrn ?? (mode === 'new' ? 'Dibuat saat disimpan' : '-')}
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
			<FormError message={failure} />
			<Button
				onclick={register}
				loading={busy}
				disabled={!session.can('visit.visit.manage') ||
					(mode === 'new' && !session.can('patient.patient.manage'))}
			>
				{mode === 'new' && !patient ? 'Simpan pasien dan daftarkan' : 'Daftarkan kunjungan'}
			</Button>
			{#if patient && !patient.isNew}
				<a
					class="text-sm text-primary underline"
					href={resolve('/(app)/patients/[id]', { id: patient.id })}
				>
					Buka data pasien
				</a>
			{/if}
		</aside>
	</div>
{/if}
