<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The operating theatre: the day's schedule by theatre, booking an
     operation for an inpatient or emergency patient, the WHO Surgical
     Safety Checklist phase by phase, the operation report (printable) and
     the theatres themselves. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatDateTime, t } from '@rosela/i18n';
	import { Badge, Button, Card, Dialog, Field, Input, Select, Textarea } from '@rosela/ui';
	import { onMount } from 'svelte';
	import { page } from '$app/state';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import { formatDate, formatTime, readNumber, sexShort } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';

	type Booking = Schemas['SurgeryBooking'];
	type Phase = Schemas['ChecklistPhase'];
	type AnswerValue = Schemas['Answer'];

	const facility_id = session.facilityId!;
	const can = {
		book: session.can('surgery.booking.manage'),
		checklist: session.can('surgery.checklist.record'),
		report: session.can('surgery.report.write'),
		manage: session.can('surgery.theatre.manage')
	};
	const today = () => new Date().toLocaleDateString('sv-SE', { timeZone: 'Asia/Jakarta' });

	let view = $state<'schedule' | 'theatres'>('schedule');
	let dialog = $state<'book' | 'checklist' | 'report' | 'move' | 'cancel' | 'theatre' | null>(null);
	let day = $state(today());
	let bookings = $state<Booking[]>([]);
	let current = $state<Booking | null>(null);
	let theatres = $state<Schemas['Theatre'][]>([]);
	let doctors = $state<Schemas['Employee'][]>([]);
	let tariffs = $state<Schemas['Tariff'][]>([]);
	let admissions = $state<Schemas['Admission'][]>([]);
	let phases = $state<Schemas['ChecklistPhaseItems'][]>([]);
	let failure = $state<string | null>(null);
	let busy = $state(false);

	const active = $derived(theatres.filter((x) => x.is_active));
	const byTheatre = $derived(
		active
			.map((th) => ({ theatre: th, items: bookings.filter((b) => b.theatre_id === th.id) }))
			.filter((g) => g.items.length > 0 || bookings.length === 0)
	);

	const statusTone = (s: Schemas['BookingStatus']) =>
		s === 'completed'
			? 'success'
			: s === 'in_progress'
				? 'primary'
				: s === 'cancelled'
					? 'neutral'
					: 'neutral';

	async function loadReference() {
		const [th, e, tf, ck] = await Promise.all([
			api.GET('/api/v1/facilities/{facility_id}/surgery/theatres', {
				params: { path: { facility_id } }
			}),
			api.GET('/api/v1/facilities/{facility_id}/employees', {
				params: { path: { facility_id }, query: {} }
			}),
			api.GET('/api/v1/facilities/{facility_id}/tariffs', { params: { path: { facility_id } } }),
			api.GET('/api/v1/surgery/checklist')
		]);
		theatres = th.data?.items ?? [];
		doctors = (e.data?.items ?? []).filter(
			(x) =>
				x.is_active &&
				(x.practitioner_kind === 'doctor' ||
					x.practitioner_kind === 'specialist' ||
					x.practitioner_kind === 'dentist')
		);
		tariffs = (tf.data?.items ?? []).filter((x) => x.is_active);
		phases = ck.data?.items ?? [];
		if (th.error) failure = errorText(th.error);
	}

	async function loadDay() {
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/surgery/bookings', {
			params: { path: { facility_id }, query: { date: day } }
		});
		if (data) {
			bookings = data.items;
			if (current) current = data.items.find((b) => b.id === current!.id) ?? current;
		} else failure = errorText(error);
	}

	onMount(async () => {
		await loadReference();
		const visit = page.url.searchParams.get('visit');
		if (visit && can.book) {
			await openBooking();
			form.visit_id = visit;
		}
	});
	$effect(() => {
		void day;
		loadDay();
		const timer = setInterval(loadDay, 30_000);
		return () => clearInterval(timer);
	});

	// ----- one booking --------------------------------------------------------------
	let answers = $state<Record<string, AnswerValue | ''>>({});
	let checklistNote = $state('');
	const emptyReport = {
		preoperative_diagnosis: '',
		postoperative_diagnosis: '',
		procedure_performed: '',
		findings: '',
		complications: '',
		blood_loss_ml: '',
		specimen: '',
		implant: ''
	};
	let report = $state({ ...emptyReport });
	let cancelReason = $state('');
	let move = $state({ theatre_id: '', scheduled_at: '', expected_minutes: 60 });

	/** The next checklist phase, or null when all are recorded. */
	const nextPhase = $derived.by((): Phase | null => {
		if (!current || current.status === 'cancelled' || current.status === 'completed') return null;
		const done = new Set(current.checklist.map((c) => c.phase));
		for (const p of ['sign_in', 'time_out', 'sign_out'] as Phase[]) {
			if (!done.has(p)) {
				if (p === 'sign_out' && current.status !== 'in_progress') return null;
				return p;
			}
		}
		return null;
	});
	const nextItems = $derived(phases.find((p) => p.phase === nextPhase)?.items ?? []);

	function localInput(iso: string): string {
		const d = new Date(iso);
		const pad = (n: number) => String(n).padStart(2, '0');
		return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}T${pad(d.getHours())}:${pad(d.getMinutes())}`;
	}

	function take(b: Booking) {
		current = b;
		answers = {};
		checklistNote = '';
		cancelReason = '';
		report = {
			...emptyReport,
			preoperative_diagnosis: b.diagnosis,
			postoperative_diagnosis: b.diagnosis,
			procedure_performed: b.planned_procedure
		};
		move = {
			theatre_id: b.theatre_id,
			scheduled_at: localInput(b.scheduled_at),
			expected_minutes: b.expected_minutes
		};
	}

	async function after(res: { data?: Booking; error?: unknown }) {
		busy = false;
		if (res.data) {
			failure = null;
			dialog = null;
			take(res.data);
			await loadDay();
		} else failure = errorText(res.error);
	}

	function openDialog(which: NonNullable<typeof dialog>) {
		failure = null;
		dialog = which;
	}

	const path = () => ({ facility_id, booking_id: current!.id });

	async function saveChecklist(e: SubmitEvent) {
		e.preventDefault();
		if (!nextPhase) return;
		busy = true;
		const filled: Record<string, AnswerValue> = {};
		for (const [k, v] of Object.entries(answers)) if (v) filled[k] = v;
		await after(
			await api.POST('/api/v1/facilities/{facility_id}/surgery/bookings/{booking_id}/checklist', {
				params: { path: path() },
				body: { phase: nextPhase, answers: filled, note: checklistNote.trim() || undefined }
			})
		);
	}

	async function start() {
		busy = true;
		await after(
			await api.POST('/api/v1/facilities/{facility_id}/surgery/bookings/{booking_id}/start', {
				params: { path: path() }
			})
		);
	}

	async function complete() {
		busy = true;
		await after(
			await api.POST('/api/v1/facilities/{facility_id}/surgery/bookings/{booking_id}/complete', {
				params: { path: path() }
			})
		);
	}

	async function saveReport(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const blank = (v: string) => (v.trim() === '' ? undefined : v.trim());
		await after(
			await api.POST('/api/v1/facilities/{facility_id}/surgery/bookings/{booking_id}/report', {
				params: { path: path() },
				body: {
					preoperative_diagnosis: report.preoperative_diagnosis,
					postoperative_diagnosis: report.postoperative_diagnosis,
					procedure_performed: report.procedure_performed,
					findings: blank(report.findings),
					complications: blank(report.complications),
					blood_loss_ml: readNumber(report.blood_loss_ml),
					specimen: blank(report.specimen),
					implant: blank(report.implant)
				}
			})
		);
	}

	async function cancel(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		await after(
			await api.POST('/api/v1/facilities/{facility_id}/surgery/bookings/{booking_id}/cancel', {
				params: { path: path() },
				body: { reason: cancelReason }
			})
		);
	}

	async function reschedule(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		await after(
			await api.PUT('/api/v1/facilities/{facility_id}/surgery/bookings/{booking_id}/schedule', {
				params: { path: path() },
				body: {
					theatre_id: move.theatre_id,
					scheduled_at: new Date(move.scheduled_at).toISOString(),
					expected_minutes: Number(move.expected_minutes)
				}
			})
		);
	}

	// ----- booking ------------------------------------------------------------------
	const emptyForm = {
		visit_id: '',
		theatre_id: '',
		scheduled_at: '',
		expected_minutes: 60,
		urgency: 'elective' as Schemas['Urgency'],
		planned_procedure: '',
		diagnosis: '',
		surgeon_id: '',
		anaesthetist_id: '',
		anaesthesia: 'general' as Schemas['Anaesthesia'],
		asa_class: '',
		asa_emergency: false,
		tariff_id: '',
		note: ''
	};
	let form = $state({ ...emptyForm });

	async function openBooking() {
		form = { ...emptyForm, theatre_id: active[0]?.id ?? '' };
		openDialog('book');
		const { data } = await api.GET('/api/v1/facilities/{facility_id}/inpatient/admissions', {
			params: { path: { facility_id }, query: {} }
		});
		admissions = data?.items ?? [];
	}

	async function book(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const blank = (v: string) => (v.trim() === '' ? undefined : v.trim());
		const { data, error } = await api.POST('/api/v1/facilities/{facility_id}/surgery/bookings', {
			params: { path: { facility_id } },
			body: {
				visit_id: form.visit_id,
				theatre_id: form.theatre_id,
				scheduled_at: form.scheduled_at ? new Date(form.scheduled_at).toISOString() : '',
				expected_minutes: Number(form.expected_minutes),
				urgency: form.urgency,
				planned_procedure: form.planned_procedure,
				diagnosis: form.diagnosis,
				surgeon_id: form.surgeon_id,
				anaesthetist_id: blank(form.anaesthetist_id),
				anaesthesia: form.anaesthesia,
				asa_class: form.asa_class === '' ? undefined : Number(form.asa_class),
				asa_emergency: form.asa_emergency,
				tariff_id: blank(form.tariff_id),
				note: blank(form.note)
			}
		});
		busy = false;
		if (data) {
			failure = null;
			day = data.scheduled_at
				? new Date(data.scheduled_at).toLocaleDateString('sv-SE', { timeZone: 'Asia/Jakarta' })
				: day;
			view = 'schedule';
			dialog = null;
			take(data);
			await loadDay();
		} else failure = errorText(error);
	}

	// ----- theatres -----------------------------------------------------------------
	let theatre = $state({ code: '', name: '' });
	let theatreEdit = $state<string | null>(null);

	function startTheatre(x?: Schemas['Theatre']) {
		theatreEdit = x?.id ?? null;
		theatre = { code: x?.code ?? '', name: x?.name ?? '' };
		openDialog('theatre');
	}

	async function saveTheatre(e: SubmitEvent) {
		e.preventDefault();
		const existing = theatres.find((x) => x.id === theatreEdit);
		const body = { ...theatre, is_active: existing?.is_active ?? true };
		const { error } = theatreEdit
			? await api.PUT('/api/v1/facilities/{facility_id}/surgery/theatres/{theatre_id}', {
					params: { path: { facility_id, theatre_id: theatreEdit } },
					body
				})
			: await api.POST('/api/v1/facilities/{facility_id}/surgery/theatres', {
					params: { path: { facility_id } },
					body
				});
		if (error) failure = errorText(error);
		else {
			failure = null;
			dialog = null;
			await loadReference();
		}
	}

	async function toggleTheatre(x: Schemas['Theatre']) {
		const { error } = await api.PUT(
			'/api/v1/facilities/{facility_id}/surgery/theatres/{theatre_id}',
			{
				params: { path: { facility_id, theatre_id: x.id } },
				body: { code: x.code, name: x.name, is_active: !x.is_active }
			}
		);
		if (error) failure = errorText(error);
		else await loadReference();
	}
</script>

<div class="flex flex-wrap items-end justify-between gap-4 print:hidden">
	<div>
		<h1 class="text-2xl font-extrabold">{t('nav.surgery')}</h1>
		<p class="text-sm text-muted-foreground">
			Operasi dimulai setelah sign in dan time out, lalu selesai dengan laporan operasi dan sign
			out.
		</p>
	</div>
	<div class="flex flex-wrap gap-1.5">
		<Button
			size="sm"
			variant={view === 'schedule' ? 'default' : 'outline'}
			onclick={() => (view = 'schedule')}
		>
			Jadwal
		</Button>
		{#if can.book}
			<Button size="sm" variant="outline" onclick={openBooking}>Jadwalkan operasi</Button>
		{/if}
		{#if can.manage}
			<Button
				size="sm"
				variant={view === 'theatres' ? 'default' : 'outline'}
				onclick={() => (view = 'theatres')}
			>
				Kamar operasi
			</Button>
		{/if}
	</div>
</div>

<FormError message={dialog ? null : failure} />

{#if view === 'schedule'}
	<div class="flex flex-wrap items-end gap-3 print:hidden">
		<Field label="Tanggal" id="day">
			<Input id="day" type="date" bind:value={day} />
		</Field>
		<Button variant="outline" onclick={() => (day = today())}>Hari ini</Button>
	</div>
	<div class="flex flex-wrap items-start gap-4">
		<Card class="min-w-72 flex-[1_1_320px] print:hidden">
			{#if active.length === 0}
				<p class="px-3 py-6 text-center text-sm text-muted-foreground">
					Belum ada kamar operasi. Tambahkan di menu Kamar operasi.
				</p>
			{/if}
			{#each byTheatre as g (g.theatre.id)}
				<h2 class="px-3 pt-2 text-xs font-semibold text-muted-foreground uppercase">
					{g.theatre.name}
				</h2>
				<ul class="grid gap-1">
					{#each g.items as b (b.id)}
						<li>
							<button
								class="grid w-full gap-0.5 rounded-md px-3 py-2 text-left text-sm hover:bg-muted {current?.id ===
								b.id
									? 'bg-secondary'
									: ''}"
								onclick={() => take(b)}
							>
								<span class="flex items-center justify-between gap-2">
									<span class="font-semibold">
										{formatTime(b.scheduled_at)} · {b.patient_name}
									</span>
									{#if b.urgency !== 'elective'}
										<Badge tone="danger">{t(`surgery.urgency.${b.urgency}`)}</Badge>
									{/if}
								</span>
								<span class="text-xs text-muted-foreground">
									{b.planned_procedure} · {b.surgeon_name}
								</span>
								<span class="text-xs">{t(`surgery.status.${b.status}`)}</span>
							</button>
						</li>
					{:else}
						<li class="px-3 py-3 text-sm text-muted-foreground">Tidak ada jadwal.</li>
					{/each}
				</ul>
			{/each}
		</Card>

		<section class="grid min-w-0 flex-[3_1_520px] gap-4">
			{#if current}
				<Card>
					<div class="flex flex-wrap items-start justify-between gap-3">
						<div>
							<p class="text-lg font-bold">{current.patient_name}</p>
							<p class="text-sm text-muted-foreground">
								No. RM {current.mrn} · {sexShort(current.sex)} · {formatDate(current.birth_date)}
								({current.age_years} tahun) · {current.unit_name}
							</p>
							<p class="mt-1 text-sm"><strong>{current.planned_procedure}</strong></p>
							<p class="text-sm">Diagnosis: {current.diagnosis}</p>
							<p class="font-mono text-xs text-muted-foreground">{current.number}</p>
						</div>
						<span class="flex gap-1">
							{#if current.urgency !== 'elective'}
								<Badge tone="danger">{t(`surgery.urgency.${current.urgency}`)}</Badge>
							{/if}
							<Badge tone={statusTone(current.status)}>
								{t(`surgery.status.${current.status}`)}
							</Badge>
						</span>
					</div>
					<dl class="mt-3 grid gap-x-6 gap-y-1 text-sm sm:grid-cols-2">
						<div>
							<dt class="text-muted-foreground">Jadwal</dt>
							<dd>
								{current.theatre_name}, {formatDateTime(current.scheduled_at)} ({current.expected_minutes}
								menit)
							</dd>
						</div>
						<div>
							<dt class="text-muted-foreground">Operator</dt>
							<dd>{current.surgeon_name}</dd>
						</div>
						<div>
							<dt class="text-muted-foreground">Anestesi</dt>
							<dd>
								{t(`surgery.anaesthesia.${current.anaesthesia}`)}
								{current.anaesthetist_name ? `· ${current.anaesthetist_name}` : ''}
							</dd>
						</div>
						<div>
							<dt class="text-muted-foreground">Status ASA</dt>
							<dd>
								{current.asa_class
									? `ASA ${current.asa_class}${current.asa_emergency ? 'E' : ''}`
									: '-'}
							</dd>
						</div>
						{#if current.started_at}
							<div>
								<dt class="text-muted-foreground">Mulai</dt>
								<dd>{formatDateTime(current.started_at)}</dd>
							</div>
						{/if}
						{#if current.ended_at}
							<div>
								<dt class="text-muted-foreground">Selesai</dt>
								<dd>{formatDateTime(current.ended_at)}</dd>
							</div>
						{/if}
						{#if current.tariff_name}
							<div>
								<dt class="text-muted-foreground">Tarif</dt>
								<dd>{current.tariff_name}</dd>
							</div>
						{/if}
						{#if current.cancelled_reason}
							<div>
								<dt class="text-muted-foreground">Alasan batal</dt>
								<dd>{current.cancelled_reason}</dd>
							</div>
						{/if}
					</dl>
					{#if current.note}<p class="mt-2 text-sm">Catatan: {current.note}</p>{/if}
				</Card>

				<Card title="Surgical Safety Checklist">
					<ol class="grid gap-3 text-sm">
						{#each current.checklist as c (c.phase)}
							<li>
								<p class="font-semibold">{t(`surgery.phase.${c.phase}`)}</p>
								<ul class="ml-4 list-disc text-muted-foreground">
									{#each Object.entries(c.answers) as [code, a] (code)}
										<li>
											{t(`surgery.item.${code}`)}: {a === 'yes' ? 'Ya' : 'Tidak berlaku'}
										</li>
									{/each}
								</ul>
								<p class="text-xs text-muted-foreground">
									{c.recorded_by_name}, {formatDateTime(c.recorded_at)}
									{c.note ? `· ${c.note}` : ''}
								</p>
							</li>
						{:else}
							<li class="text-muted-foreground">Belum ada fase yang dicatat.</li>
						{/each}
					</ol>
					{#if nextPhase && can.checklist}
						<Button class="mt-4 print:hidden" onclick={() => openDialog('checklist')}>
							Isi {t(`surgery.phase.${nextPhase}`)}
						</Button>
					{/if}
				</Card>

				{#if current.report}
					<Card title="Laporan operasi">
						<dl class="grid gap-2 text-sm">
							<div>
								<dt class="text-muted-foreground">Diagnosis pra operasi</dt>
								<dd>{current.report.preoperative_diagnosis}</dd>
							</div>
							<div>
								<dt class="text-muted-foreground">Diagnosis pasca operasi</dt>
								<dd>{current.report.postoperative_diagnosis}</dd>
							</div>
							<div>
								<dt class="text-muted-foreground">Tindakan</dt>
								<dd class="whitespace-pre-line">{current.report.procedure_performed}</dd>
							</div>
							{#if current.report.findings}
								<div>
									<dt class="text-muted-foreground">Temuan</dt>
									<dd class="whitespace-pre-line">{current.report.findings}</dd>
								</div>
							{/if}
							<div>
								<dt class="text-muted-foreground">Komplikasi</dt>
								<dd>{current.report.complications ?? 'Tidak ada'}</dd>
							</div>
							{#if current.report.blood_loss_ml != null}
								<div>
									<dt class="text-muted-foreground">Perdarahan</dt>
									<dd>{current.report.blood_loss_ml} ml</dd>
								</div>
							{/if}
							{#if current.report.specimen}
								<div>
									<dt class="text-muted-foreground">Spesimen</dt>
									<dd>{current.report.specimen}</dd>
								</div>
							{/if}
							{#if current.report.implant}
								<div>
									<dt class="text-muted-foreground">Implan</dt>
									<dd>{current.report.implant}</dd>
								</div>
							{/if}
						</dl>
						<p class="mt-2 text-xs text-muted-foreground">
							{current.report.author_name}, {formatDateTime(current.report.written_at)}
						</p>
					</Card>
				{:else if current.status === 'in_progress' && can.report}
					<Card title="Laporan operasi" class="print:hidden">
						<p class="mb-3 text-sm text-muted-foreground">
							Laporan operasi wajib diisi sebelum operasi diselesaikan.
						</p>
						<Button onclick={() => openDialog('report')}>Tulis laporan operasi</Button>
					</Card>
				{/if}

				<div class="flex flex-wrap items-end gap-3 print:hidden">
					{#if current.status === 'scheduled' && can.book}
						<Button
							onclick={start}
							loading={busy}
							disabled={!current.checklist.some((c) => c.phase === 'time_out')}
						>
							Mulai operasi
						</Button>
					{/if}
					{#if current.status === 'in_progress' && can.book}
						<Button
							onclick={complete}
							loading={busy}
							disabled={!current.report || !current.checklist.some((c) => c.phase === 'sign_out')}
						>
							Selesaikan operasi
						</Button>
					{/if}
					{#if current.status === 'scheduled' && can.book}
						<Button variant="outline" onclick={() => openDialog('move')}>Ubah jadwal</Button>
						<Button variant="ghost" onclick={() => openDialog('cancel')}>Batalkan operasi</Button>
					{/if}
					{#if current.report}
						<Button variant="outline" onclick={() => window.print()}>Cetak laporan</Button>
					{/if}
				</div>
			{:else}
				<p class="rounded-xl border bg-card p-6 text-muted-foreground">
					Pilih operasi di jadwal untuk mengisi checklist atau laporan operasi.
				</p>
			{/if}
		</section>
	</div>
{:else}
	<div><Button onclick={() => startTheatre()}>Tambah kamar operasi</Button></div>
	<Card>
		<ul class="grid gap-2">
			{#each theatres as x (x.id)}
				<li class="flex flex-wrap items-center justify-between gap-2 text-sm">
					<span><span class="font-mono text-xs">{x.code}</span> · {x.name}</span>
					<span class="flex items-center gap-2">
						<Badge tone={x.is_active ? 'success' : 'neutral'}>
							{x.is_active ? 'Aktif' : 'Nonaktif'}
						</Badge>
						<Button size="sm" variant="ghost" onclick={() => startTheatre(x)}>Ubah</Button>
						<Button size="sm" variant="ghost" onclick={() => toggleTheatre(x)}>
							{x.is_active ? 'Nonaktifkan' : 'Aktifkan'}
						</Button>
					</span>
				</li>
			{:else}
				<li class="text-sm text-muted-foreground">Belum ada kamar operasi.</li>
			{/each}
		</ul>
	</Card>
{/if}

<Dialog
	open={dialog === 'book'}
	title="Jadwalkan operasi"
	description="Untuk pasien rawat inap yang sedang dirawat, atau kunjungan yang dibuka dari IGD."
	size="lg"
	error={failure}
	onclose={() => {
		dialog = null;
		failure = null;
	}}
>
	<form class="grid gap-4" onsubmit={book} novalidate>
		<div class="grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
			<div class="sm:col-span-2 lg:col-span-3">
				<Field label="Pasien" id="b-visit">
					<Select id="b-visit" bind:value={form.visit_id}>
						<option value="">Pilih pasien</option>
						{#if form.visit_id && !admissions.some((a) => a.visit.id === form.visit_id)}
							<option value={form.visit_id}>Kunjungan yang dipilih</option>
						{/if}
						{#each admissions as a (a.visit.id)}
							<option value={a.visit.id}>
								{a.visit.patient_name} · {a.visit.mrn} · {a.room_name ?? ''}
								{a.bed_code ?? ''}
							</option>
						{/each}
					</Select>
				</Field>
			</div>
			<Field label="Kamar operasi" id="b-theatre">
				<Select id="b-theatre" bind:value={form.theatre_id}>
					{#each active as x (x.id)}<option value={x.id}>{x.name}</option>{/each}
				</Select>
			</Field>
			<Field label="Waktu" id="b-at">
				<Input id="b-at" type="datetime-local" bind:value={form.scheduled_at} />
			</Field>
			<Field label="Perkiraan durasi (menit)" id="b-min">
				<Input id="b-min" type="number" min="10" bind:value={form.expected_minutes} />
			</Field>
			<Field label="Sifat operasi" id="b-urgency">
				<Select id="b-urgency" bind:value={form.urgency}>
					{#each ['elective', 'urgent', 'emergency'] as const as u (u)}
						<option value={u}>{t(`surgery.urgency.${u}`)}</option>
					{/each}
				</Select>
			</Field>
			<div class="sm:col-span-2">
				<Field label="Rencana tindakan" id="b-proc">
					<Input id="b-proc" bind:value={form.planned_procedure} />
				</Field>
			</div>
			<div class="sm:col-span-2 lg:col-span-3">
				<Field label="Diagnosis" id="b-diag">
					<Input id="b-diag" bind:value={form.diagnosis} />
				</Field>
			</div>
			<Field label="Operator" id="b-surgeon">
				<Select id="b-surgeon" bind:value={form.surgeon_id}>
					<option value="">Pilih dokter</option>
					{#each doctors as d (d.id)}<option value={d.id}>{d.full_name}</option>{/each}
				</Select>
			</Field>
			<Field label="Jenis anestesi" id="b-anaes">
				<Select id="b-anaes" bind:value={form.anaesthesia}>
					{#each ['general', 'regional', 'local', 'sedation'] as const as a (a)}
						<option value={a}>{t(`surgery.anaesthesia.${a}`)}</option>
					{/each}
				</Select>
			</Field>
			<Field label="Dokter anestesi" id="b-anaesthetist">
				<Select id="b-anaesthetist" bind:value={form.anaesthetist_id}>
					<option value="">Tanpa dokter anestesi</option>
					{#each doctors as d (d.id)}<option value={d.id}>{d.full_name}</option>{/each}
				</Select>
			</Field>
			<Field label="Status ASA" id="b-asa">
				<Select id="b-asa" bind:value={form.asa_class}>
					<option value="">Belum dinilai</option>
					{#each [1, 2, 3, 4, 5, 6] as n (n)}<option value={String(n)}>ASA {n}</option>{/each}
				</Select>
			</Field>
			<label class="flex items-center gap-2 self-end text-sm">
				<input type="checkbox" bind:checked={form.asa_emergency} />
				Operasi darurat (ASA E)
			</label>
			<Field label="Tarif operasi" id="b-tariff">
				<Select id="b-tariff" bind:value={form.tariff_id}>
					<option value="">Tanpa tarif</option>
					{#each tariffs as x (x.id)}<option value={x.id}>{x.name}</option>{/each}
				</Select>
			</Field>
			<div class="sm:col-span-2 lg:col-span-3">
				<Field label="Catatan" id="b-note">
					<Textarea id="b-note" bind:value={form.note} rows={2} />
				</Field>
			</div>
		</div>
		<FormActions label="Simpan jadwal" loading={busy} oncancel={() => (dialog = null)} />
	</form>
</Dialog>

<Dialog
	open={dialog === 'checklist' && !!nextPhase}
	title={nextPhase ? t(`surgery.phase.${nextPhase}`) : ''}
	description={current ? `${current.patient_name} · ${current.planned_procedure}` : undefined}
	error={failure}
	onclose={() => {
		dialog = null;
		failure = null;
	}}
>
	<form class="grid gap-3" onsubmit={saveChecklist} novalidate>
		{#each nextItems as i (i.code)}
			<fieldset class="flex flex-wrap items-center gap-3 text-sm">
				<legend class="sr-only">{t(`surgery.item.${i.code}`)}</legend>
				<span class="min-w-64 flex-1">{t(`surgery.item.${i.code}`)}</span>
				<label class="flex items-center gap-1">
					<input type="radio" name={i.code} value="yes" bind:group={answers[i.code]} />
					Ya
				</label>
				{#if i.may_not_apply}
					<label class="flex items-center gap-1">
						<input type="radio" name={i.code} value="not_applicable" bind:group={answers[i.code]} />
						Tidak berlaku
					</label>
				{/if}
			</fieldset>
		{/each}
		<Field label="Catatan" id="ck-note">
			<Input id="ck-note" bind:value={checklistNote} />
		</Field>
		<FormActions label="Simpan checklist" loading={busy} oncancel={() => (dialog = null)} />
	</form>
</Dialog>

<Dialog
	open={dialog === 'report'}
	title="Laporan operasi"
	description={current?.patient_name}
	size="lg"
	error={failure}
	onclose={() => {
		dialog = null;
		failure = null;
	}}
>
	<form class="grid gap-4" onsubmit={saveReport} novalidate>
		<div class="grid gap-4 sm:grid-cols-2">
			<Field label="Diagnosis pra operasi" id="r-pre">
				<Input id="r-pre" bind:value={report.preoperative_diagnosis} />
			</Field>
			<Field label="Diagnosis pasca operasi" id="r-post">
				<Input id="r-post" bind:value={report.postoperative_diagnosis} />
			</Field>
			<div class="sm:col-span-2">
				<Field label="Tindakan yang dikerjakan" id="r-proc">
					<Textarea id="r-proc" bind:value={report.procedure_performed} rows={3} />
				</Field>
			</div>
			<div class="sm:col-span-2">
				<Field label="Temuan" id="r-find">
					<Textarea id="r-find" bind:value={report.findings} rows={3} />
				</Field>
			</div>
			<Field label="Komplikasi" id="r-comp">
				<Input id="r-comp" bind:value={report.complications} />
			</Field>
			<Field label="Perdarahan (ml)" id="r-blood">
				<Input id="r-blood" type="number" min="0" bind:value={report.blood_loss_ml} />
			</Field>
			<Field label="Spesimen" id="r-spec">
				<Input id="r-spec" bind:value={report.specimen} />
			</Field>
			<Field label="Implan" id="r-impl">
				<Input id="r-impl" bind:value={report.implant} />
			</Field>
		</div>
		<FormActions label="Simpan laporan" loading={busy} oncancel={() => (dialog = null)} />
	</form>
</Dialog>

<Dialog
	open={dialog === 'move'}
	title="Ubah jadwal operasi"
	size="sm"
	error={failure}
	onclose={() => {
		dialog = null;
		failure = null;
	}}
>
	<form class="grid gap-4" onsubmit={reschedule} novalidate>
		<Field label="Kamar" id="m-theatre">
			<Select id="m-theatre" bind:value={move.theatre_id}>
				{#each active as x (x.id)}<option value={x.id}>{x.name}</option>{/each}
			</Select>
		</Field>
		<Field label="Waktu" id="m-at">
			<Input id="m-at" type="datetime-local" bind:value={move.scheduled_at} />
		</Field>
		<Field label="Perkiraan durasi (menit)" id="m-min">
			<Input id="m-min" type="number" min="10" bind:value={move.expected_minutes} />
		</Field>
		<FormActions label="Simpan jadwal" loading={busy} oncancel={() => (dialog = null)} />
	</form>
</Dialog>

<Dialog
	open={dialog === 'cancel'}
	title="Batalkan operasi"
	size="sm"
	error={failure}
	onclose={() => {
		dialog = null;
		failure = null;
	}}
>
	<form class="grid gap-4" onsubmit={cancel}>
		<Field label="Alasan batal" id="cancel-reason">
			<Input id="cancel-reason" bind:value={cancelReason} />
		</Field>
		<FormActions
			label="Batalkan operasi"
			loading={busy}
			disabled={!cancelReason.trim()}
			oncancel={() => (dialog = null)}
		/>
	</form>
</Dialog>

<Dialog
	open={dialog === 'theatre'}
	title={theatreEdit ? 'Ubah kamar operasi' : 'Tambah kamar operasi'}
	size="sm"
	error={failure}
	onclose={() => {
		dialog = null;
		failure = null;
	}}
>
	<form class="grid gap-4" onsubmit={saveTheatre} novalidate>
		<Field label="Kode" id="t-code">
			<Input id="t-code" bind:value={theatre.code} disabled={!!theatreEdit} />
		</Field>
		<Field label="Nama" id="t-name"><Input id="t-name" bind:value={theatre.name} /></Field>
		<FormActions
			label={theatreEdit ? t('action.save') : t('action.add')}
			oncancel={() => (dialog = null)}
		/>
	</form>
</Dialog>
