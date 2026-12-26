<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- APM (anjungan pendaftaran mandiri). A returning patient types their
     medical record number or NIK and birth date, chooses the polyclinic and
     doctor, and takes a printed queue number. New patients and BPJS
     patients go to the registration desk. A kiosk placed at the cashier,
     pharmacy or laboratory also gives their queue numbers with one touch,
     without asking who you are. The screen is public: it shows initials,
     never a full name. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { Button } from '@rosela/ui';
	import { onMount } from 'svelte';
	import { resolve } from '$app/paths';
	import { call } from '#lib/api.js';
	import { clock } from '#lib/clock.svelte.js';
	import { device } from '#lib/device.svelte.js';

	type Step = 'start' | 'identify' | 'service' | 'ticket';
	const time = clock();
	const IDLE_MS = 60_000;

	let step = $state<Step>('start');
	let identifier = $state('');
	let day = $state('');
	let month = $state('');
	let year = $state('');
	let focus = $state<'identifier' | 'day' | 'month' | 'year'>('identifier');
	let who = $state<Schemas['KioskPatient'] | null>(null);
	let services = $state<Schemas['KioskService'][]>([]);
	let ticket = $state<Schemas['KioskTicket'] | null>(null);
	let serviceTicket = $state<Schemas['KioskServiceTicket'] | null>(null);
	let menu = $state<Schemas['KioskMenu'] | null>(null);
	let failure = $state<string | null>(null);
	let busy = $state(false);
	let lastTouch = $state(Date.now());

	const birthDate = $derived(
		year.length === 4 && day && month
			? `${year}-${month.padStart(2, '0')}-${day.padStart(2, '0')}`
			: ''
	);

	async function loadMenu() {
		const r = await call<Schemas['KioskMenu']>('/api/v1/devices/kiosk/menu');
		if (r.data) menu = r.data;
	}

	onMount(() => {
		void loadMenu();
		// Back to the start when nobody touched the screen for a while.
		const id = setInterval(() => {
			if (step !== 'start' && Date.now() - lastTouch > (step === 'ticket' ? 20_000 : IDLE_MS)) {
				reset();
			}
		}, 2_000);
		return () => clearInterval(id);
	});

	function reset() {
		// Picks up units an admin changed while the kiosk was in use.
		if (step !== 'start') void device.refresh().then(loadMenu);
		step = 'start';
		identifier = day = month = year = '';
		focus = 'identifier';
		who = null;
		ticket = null;
		serviceTicket = null;
		failure = null;
	}

	const limits = { identifier: 16, day: 2, month: 2, year: 4 } as const;
	function press(key: string) {
		failure = null;
		const value = { identifier, day, month, year }[focus];
		const next = key === 'del' ? value.slice(0, -1) : (value + key).slice(0, limits[focus]);
		if (focus === 'identifier') identifier = next;
		else if (focus === 'day') day = next;
		else if (focus === 'month') month = next;
		else year = next;
		if (key !== 'del' && next.length === limits[focus]) {
			if (focus === 'day') focus = 'month';
			else if (focus === 'month') focus = 'year';
		}
	}

	async function identify() {
		if (!identifier || !birthDate) {
			failure = 'Isi No. RM atau NIK dan tanggal lahir.';
			return;
		}
		busy = true;
		const [p, s] = await Promise.all([
			call<Schemas['KioskPatient']>('/api/v1/devices/kiosk/identify', {
				identifier,
				birth_date: birthDate
			}),
			call<{ items: Schemas['KioskService'][] }>('/api/v1/devices/kiosk/services')
		]);
		busy = false;
		if (p.error !== null) {
			failure = p.error;
			return;
		}
		who = p.data;
		services = s.data?.items ?? [];
		step = 'service';
	}

	// In the kiosk shell the ticket goes to the thermal printer (ESC/POS
	// markup of crates/escpos); in a browser to the print dialog.
	async function printTicket(t: Schemas['KioskTicket']) {
		const invoke = (
			window as unknown as {
				__TAURI_INTERNALS__?: {
					invoke: (cmd: string, args?: Record<string, unknown>) => Promise<unknown>;
				};
			}
		).__TAURI_INTERNALS__?.invoke;
		if (!invoke) {
			setTimeout(() => window.print(), 300);
			return;
		}
		try {
			await invoke('print_ticket', {
				lines: [
					`## ${device.me?.facility_name ?? 'Rosela-SIMRS'}`,
					`^ Nomor antrean ${t.unit_name}`,
					`# ${t.queue_code}`,
					`^ ${t.practitioner_name ?? ''}`,
					'---',
					`${t.initials} - ${t.mrn}`,
					`${t.ahead} pasien di depan Anda`,
					'---',
					'^ Simpan tiket ini sampai dipanggil.'
				]
			});
		} catch {
			// No printer answered: the ticket stays on the screen.
		}
	}

	async function printServiceTicket(t: Schemas['KioskServiceTicket']) {
		const invoke = (
			window as unknown as {
				__TAURI_INTERNALS__?: {
					invoke: (cmd: string, args?: Record<string, unknown>) => Promise<unknown>;
				};
			}
		).__TAURI_INTERNALS__?.invoke;
		if (!invoke) {
			setTimeout(() => window.print(), 300);
			return;
		}
		try {
			await invoke('print_ticket', {
				lines: [
					`## ${device.me?.facility_name ?? 'Rosela-SIMRS'}`,
					`^ Nomor antrean ${t.unit_name}`,
					`# ${t.queue_code}`,
					'---',
					`${t.ahead} nomor di depan Anda`,
					'---',
					'^ Simpan tiket ini sampai dipanggil.'
				]
			});
		} catch {
			// No printer answered: the ticket stays on the screen.
		}
	}

	/** A number of the cashier, pharmacy or laboratory; no identity needed. */
	async function takeService(unit_id: string) {
		busy = true;
		failure = null;
		const r = await call<Schemas['KioskServiceTicket']>('/api/v1/devices/kiosk/service-tickets', {
			unit_id
		});
		busy = false;
		if (r.error !== null) {
			failure = r.error;
			return;
		}
		serviceTicket = r.data;
		step = 'ticket';
		printServiceTicket(r.data);
	}

	async function take(unit_id: string, schedule_id: string) {
		busy = true;
		const r = await call<Schemas['KioskTicket']>('/api/v1/devices/kiosk/visits', {
			identifier,
			birth_date: birthDate,
			unit_id,
			schedule_id
		});
		busy = false;
		if (r.error !== null) {
			failure = r.error;
			return;
		}
		ticket = r.data;
		step = 'ticket';
		printTicket(r.data);
	}

	const months = [
		'Jan',
		'Feb',
		'Mar',
		'Apr',
		'Mei',
		'Jun',
		'Jul',
		'Agu',
		'Sep',
		'Okt',
		'Nov',
		'Des'
	];
	const dateParts = $derived([
		['day', 'Tgl', day],
		['month', 'Bln', month],
		['year', 'Tahun', year]
	] as const);
</script>

<svelte:window onpointerdown={() => (lastTouch = Date.now())} />

<main class="flex min-h-dvh flex-col gap-8 bg-background p-8 select-none">
	<header class="flex items-center justify-between print:hidden">
		<img src="/brand/rosela-logo-horizontal-light.svg" alt="Rosela-SIMRS" class="h-12 w-auto" />
		<span class="grid text-right text-xl text-muted-foreground">
			<span class="font-semibold text-foreground">{device.me?.facility_name}</span>
			<span>{time.text}</span>
		</span>
	</header>

	{#if step === 'start'}
		<section class="grid flex-1 place-content-center gap-10 text-center">
			<div class="grid gap-3">
				<h1 class="text-5xl font-extrabold">Selamat datang</h1>
				{#if menu?.outpatient ?? true}
					<p class="text-2xl text-muted-foreground">Ambil nomor antrean poli untuk pasien lama.</p>
				{:else}
					<p class="text-2xl text-muted-foreground">Sentuh untuk mengambil nomor antrean.</p>
				{/if}
			</div>
			<div class="mx-auto grid w-full max-w-3xl gap-5">
				{#if menu?.outpatient ?? true}
					<button
						type="button"
						onclick={() => (step = 'identify')}
						class="rounded-2xl bg-primary px-16 py-10 font-heading text-4xl font-extrabold text-primary-foreground shadow-lg active:scale-[0.98]"
					>
						Ambil nomor antrean poli
					</button>
				{/if}
				{#each menu?.ticket_units ?? [] as u (u.unit_id)}
					<button
						type="button"
						disabled={busy}
						onclick={() => takeService(u.unit_id)}
						class="grid gap-1 rounded-2xl px-16 py-8 font-heading shadow-lg active:scale-[0.98] disabled:opacity-60 {menu?.outpatient
							? 'border-2 border-primary bg-card text-foreground'
							: 'bg-primary text-primary-foreground'}"
					>
						<span class="text-4xl font-extrabold">Antrean {u.unit_name}</span>
						<span class="text-xl font-semibold opacity-80">{u.waiting} menunggu</span>
					</button>
				{/each}
			</div>
			{#if failure}<p class="text-xl text-destructive" role="alert">{failure}</p>{/if}
			{#if menu?.outpatient ?? true}
				<p class="text-xl text-muted-foreground">
					Pasien baru atau pasien BPJS, silakan ke loket pendaftaran.
				</p>
			{/if}
		</section>
	{:else if step === 'identify'}
		<section class="mx-auto grid w-full max-w-3xl flex-1 content-center gap-6">
			<h1 class="text-center text-4xl font-extrabold">Masukkan data Anda</h1>
			<div class="grid gap-2">
				<span class="text-xl font-semibold">No. RM atau NIK</span>
				<button
					type="button"
					onclick={() => (focus = 'identifier')}
					class="h-20 rounded-xl border-2 bg-card px-6 text-left font-mono text-4xl tracking-widest tabular-nums {focus ===
					'identifier'
						? 'border-primary'
						: 'border-input'}"
				>
					{identifier || ' '}
				</button>
			</div>
			<div class="grid gap-2">
				<span class="text-xl font-semibold">Tanggal lahir</span>
				<div class="grid grid-cols-[1fr_1fr_1.5fr] gap-3">
					{#each dateParts as [key, label, value] (key)}
						<button
							type="button"
							onclick={() => (focus = key)}
							class="grid h-20 rounded-xl border-2 bg-card px-4 text-left {focus === key
								? 'border-primary'
								: 'border-input'}"
						>
							<span class="text-sm text-muted-foreground">{label}</span>
							<span class="font-mono text-3xl tabular-nums">
								{key === 'month' && value ? `${value} · ${months[Number(value) - 1] ?? ''}` : value}
							</span>
						</button>
					{/each}
				</div>
			</div>
			<div class="grid grid-cols-3 gap-3" aria-label="Tombol angka">
				{#each ['1', '2', '3', '4', '5', '6', '7', '8', '9', 'del', '0', 'ok'] as key (key)}
					<button
						type="button"
						onclick={() => (key === 'ok' ? identify() : press(key))}
						disabled={busy}
						class="h-20 rounded-xl text-3xl font-bold active:scale-[0.98] {key === 'ok'
							? 'bg-primary text-primary-foreground'
							: 'border bg-card'}"
					>
						{key === 'del' ? 'Hapus' : key === 'ok' ? 'Lanjut' : key}
					</button>
				{/each}
			</div>
			{#if failure}<p class="text-center text-xl text-destructive" role="alert">{failure}</p>{/if}
			<Button variant="outline" size="lg" onclick={reset}>Kembali</Button>
		</section>
	{:else if step === 'service'}
		<section class="mx-auto grid w-full max-w-4xl flex-1 content-start gap-6">
			<div class="text-center">
				<p class="text-2xl text-muted-foreground">Halo, {who?.initials} · {who?.mrn}</p>
				<h1 class="text-4xl font-extrabold">Pilih poli dan dokter</h1>
			</div>
			{#if services.length === 0}
				<p class="text-center text-2xl text-muted-foreground">
					Tidak ada jadwal dokter hari ini. Silakan ke loket pendaftaran.
				</p>
			{/if}
			{#each services as s (s.unit_id)}
				<div class="grid gap-3 rounded-2xl border bg-card p-6">
					<h2 class="text-2xl font-bold">{s.unit_name}</h2>
					{#each s.schedules as d (d.schedule_id)}
						<button
							type="button"
							disabled={busy || d.remaining === 0}
							onclick={() => take(s.unit_id, d.schedule_id)}
							class="flex items-center justify-between gap-4 rounded-xl border-2 border-input px-6 py-5 text-left text-xl active:scale-[0.99] disabled:opacity-50"
						>
							<span class="grid">
								<span class="font-semibold">{d.practitioner_name}</span>
								<span class="text-muted-foreground">{d.starts_at}–{d.ends_at}</span>
							</span>
							<span class="text-lg font-semibold">
								{d.remaining === 0 ? 'Penuh' : d.remaining == null ? '' : `Sisa ${d.remaining}`}
							</span>
						</button>
					{/each}
				</div>
			{/each}
			{#if failure}<p class="text-center text-xl text-destructive" role="alert">{failure}</p>{/if}
			<Button variant="outline" size="lg" onclick={reset}>Batal</Button>
		</section>
	{:else if serviceTicket}
		<section class="mx-auto grid w-full max-w-xl flex-1 content-center gap-6 text-center">
			<div class="grid gap-2 rounded-2xl border bg-card p-8 print:border-0 print:p-0">
				<p class="text-xl">{device.me?.facility_name}</p>
				<p class="text-2xl text-muted-foreground">Nomor antrean {serviceTicket.unit_name}</p>
				<p class="font-heading text-8xl font-extrabold text-primary tabular-nums">
					{serviceTicket.queue_code}
				</p>
				<p class="text-lg text-muted-foreground">{serviceTicket.ahead} nomor di depan Anda</p>
			</div>
			<p class="text-xl text-muted-foreground print:hidden">
				Ambil tiket Anda dan tunggu nomor dipanggil.
			</p>
			<Button size="lg" class="print:hidden" onclick={reset}>Selesai</Button>
		</section>
	{:else if ticket}
		<section class="mx-auto grid w-full max-w-xl flex-1 content-center gap-6 text-center">
			<div class="grid gap-2 rounded-2xl border bg-card p-8 print:border-0 print:p-0">
				<p class="text-xl">{device.me?.facility_name}</p>
				<p class="text-2xl text-muted-foreground">Nomor antrean {ticket.unit_name}</p>
				<p class="font-heading text-8xl font-extrabold text-primary tabular-nums">
					{ticket.queue_code}
				</p>
				<p class="text-xl">{ticket.practitioner_name ?? ''}</p>
				<p class="text-lg text-muted-foreground">
					{ticket.initials} · {ticket.mrn} · {ticket.ahead} pasien di depan Anda
				</p>
			</div>
			<p class="text-xl text-muted-foreground print:hidden">
				Ambil tiket Anda dan tunggu nomor dipanggil di layar ruang tunggu.
			</p>
			<Button size="lg" class="print:hidden" onclick={reset}>Selesai</Button>
		</section>
	{/if}

	<footer class="text-center text-sm text-muted-foreground print:hidden">
		<a href={resolve('/display')}>Layar panggil</a>
	</footer>
</main>
