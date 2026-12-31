<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The operating theatre: the day's schedule by theatre, booking an
     operation for an inpatient or emergency patient, the WHO Surgical
     Safety Checklist phase by phase, the operation report (printable) and
     the theatres themselves. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatDateTime, t } from '@rosela/i18n';
	import { Badge, Button, Card, Empty, Field, Input } from '@rosela/ui';
	import { onMount } from 'svelte';
	import { page } from '$app/state';
	import { api } from '#lib/api.js';
	import { poll } from '#lib/browser.js';
	import FormError from '#lib/components/form-error.svelte';
	import { dayOf, formatTime, today } from '#lib/format.js';
	import { activeDoctors } from '#lib/reference.js';
	import { session } from '#lib/session.svelte.js';
	import BookingDialog from './booking-dialog.svelte';
	import BookingForms from './booking-forms.svelte';
	import BookingSummary from './booking-summary.svelte';
	import OperationReport from './operation-report.svelte';
	import Theatres from './theatres.svelte';

	type Booking = Schemas['SurgeryBooking'];
	type Phase = Schemas['ChecklistPhase'];

	const facility_id = session.facilityId!;
	const can = {
		book: session.can('surgery.booking.manage'),
		checklist: session.can('surgery.checklist.record'),
		report: session.can('surgery.report.write'),
		manage: session.can('surgery.theatre.manage')
	};

	let view = $state<'schedule' | 'theatres'>('schedule');
	let bookingDialog = $state<BookingDialog>();
	let forms = $state<BookingForms>();
	let day = $state(today());
	let bookings = $state<Booking[]>([]);
	let current = $state<Booking | null>(null);
	/** Counts what was picked or saved, so that the forms start over. */
	let taken = $state(0);
	let theatres = $state<Schemas['Theatre'][]>([]);
	let doctors = $state<Schemas['Employee'][]>([]);
	let tariffs = $state<Schemas['Tariff'][]>([]);
	let phases = $state<Schemas['ChecklistPhaseItems'][]>([]);
	let failure = $state<string | null>(null);
	let busy = $state(false);

	const active = $derived(theatres.filter((x) => x.is_active));
	const byTheatre = $derived(
		active
			.map((th) => ({ theatre: th, items: bookings.filter((b) => b.theatre_id === th.id) }))
			.filter((g) => g.items.length > 0 || bookings.length === 0)
	);

	async function loadReference() {
		const [th, d, tf, ck] = await Promise.all([
			api.GET('/api/v1/facilities/{facility_id}/surgery/theatres', {
				params: { path: { facility_id } }
			}),
			activeDoctors(facility_id),
			api.GET('/api/v1/facilities/{facility_id}/tariffs', { params: { path: { facility_id } } }),
			api.GET('/api/v1/surgery/checklist')
		]);
		theatres = th.data?.items ?? [];
		doctors = d;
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
		if (visit && can.book) await bookingDialog?.start(visit);
	});
	$effect(() => {
		void day;
		return poll(loadDay);
	});

	// ----- one booking --------------------------------------------------------------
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

	/** Shows a booking with empty forms. */
	function take(b: Booking) {
		current = b;
		taken += 1;
	}

	async function after(res: { data?: Booking; error?: unknown }) {
		busy = false;
		if (res.data) await saved(res.data);
		else failure = errorText(res.error);
	}

	async function saved(b: Booking) {
		failure = null;
		take(b);
		await loadDay();
	}

	async function booked(b: Booking) {
		if (b.scheduled_at) day = dayOf(b.scheduled_at);
		view = 'schedule';
		await saved(b);
	}

	const path = () => ({ facility_id, booking_id: current!.id });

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
			<Button size="sm" variant="outline" onclick={() => bookingDialog?.start()}>
				Jadwalkan operasi
			</Button>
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

<FormError message={failure} />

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
							<Button
								variant="ghost"
								class="h-auto justify-stretch text-left font-normal whitespace-normal grid w-full gap-0.5 rounded-md px-3 py-2 text-left text-sm hover:bg-muted {current?.id ===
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
							</Button>
						</li>
					{:else}
						<li class="px-3 py-3 text-sm text-muted-foreground">Tidak ada jadwal.</li>
					{/each}
				</ul>
			{/each}
		</Card>

		<section class="grid min-w-0 flex-[3_1_520px] gap-4">
			{#if current}
				<BookingSummary booking={current} />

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
						<Button class="mt-4 print:hidden" onclick={() => forms?.open('checklist')}>
							Isi {t(`surgery.phase.${nextPhase}`)}
						</Button>
					{/if}
				</Card>

				{#if current.report}
					<OperationReport report={current.report} />
				{:else if current.status === 'in_progress' && can.report}
					<Card title="Laporan operasi" class="print:hidden">
						<p class="mb-3 text-sm text-muted-foreground">
							Laporan operasi wajib diisi sebelum operasi diselesaikan.
						</p>
						<Button onclick={() => forms?.open('report')}>Tulis laporan operasi</Button>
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
						<Button variant="outline" onclick={() => forms?.open('move')}>Ubah jadwal</Button>
						<Button variant="ghost" onclick={() => forms?.open('cancel')}>Batalkan operasi</Button>
					{/if}
					{#if current.report}
						<Button variant="outline" onclick={() => window.print()}>Cetak laporan</Button>
					{/if}
				</div>
			{:else}
				<Empty.Root class="border bg-card">
					<Empty.Description>
						Pilih operasi di jadwal untuk mengisi checklist atau laporan operasi.
					</Empty.Description>
				</Empty.Root>
			{/if}
		</section>
	</div>
{:else}
	<Theatres {theatres} onchange={loadReference} />
{/if}

<BookingDialog bind:this={bookingDialog} theatres={active} {doctors} {tariffs} onbooked={booked} />
{#if current}
	{#key taken}
		<BookingForms
			bind:this={forms}
			booking={current}
			phase={nextPhase}
			items={nextItems}
			theatres={active}
			onsaved={saved}
		/>
	{/key}
{/if}
