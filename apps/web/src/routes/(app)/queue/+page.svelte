<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Polyclinic queue (approved design "Antrean poli"): triage with vital
     signs, calling, skipping and starting the examination. Updates live
     when other staff, the kiosk or the registration desk change the queue. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
	import { Badge, Button, Card, Dialog, Field, Input, Select, Table, Tabs } from '@rosela/ui';
	import { onMount } from 'svelte';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { api } from '#lib/api.js';
	import CallVoiceToggle from '#lib/components/call-voice-toggle.svelte';
	import FormActions from '#lib/components/form-actions.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import { connectEvents } from '#lib/events.js';
	import { formatTime, readNumber, sexShort } from '#lib/format.js';
	import { activeUnits } from '#lib/reference.js';
	import { session } from '#lib/session.svelte.js';

	type Entry = Schemas['QueueEntry'];
	const facility_id = session.facilityId!;
	const STORAGE = 'rosela-queue-unit';

	let units = $state<Schemas['Unit'][]>([]);
	let schedules = $state<Schemas['Schedule'][]>([]);
	let unitId = $state('');
	let practitionerId = $state('');
	let entries = $state<Entry[]>([]);
	let filter = $state<'all' | 'waiting' | 'ready' | 'called' | 'finished'>('all');
	let failure = $state<string | null>(null);
	let busy = $state<string | null>(null);
	let triage = $state<Entry | null>(null);
	let vitals = $state(emptyVitals());
	let vitalErrors = $state<Record<string, string>>({});

	const canQueue = $derived(session.can('visit.queue.manage'));
	const canVitals = $derived(session.can('emr.vital.record'));
	const canScreen = session.can('emr.form.record') || session.can('emr.consent.record');
	const doctors = $derived(schedules.filter((s) => s.unit_id === unitId));
	const unit = $derived(units.find((u) => u.id === unitId));
	const calling = $derived(
		entries
			.filter((e) => e.visit.status === 'called' || e.visit.status === 'in_exam')
			.sort((a, b) => (b.visit.called_at ?? '').localeCompare(a.visit.called_at ?? ''))[0] ?? null
	);
	const counts = $derived({
		all: entries.length,
		waiting: entries.filter((e) => e.visit.status === 'waiting').length,
		ready: entries.filter((e) => e.visit.status === 'ready').length,
		called: entries.filter((e) => ['called', 'in_exam', 'skipped'].includes(e.visit.status)).length,
		finished: entries.filter((e) => e.visit.status === 'finished').length
	});
	const shown = $derived(
		entries.filter((e) => {
			if (filter === 'all') return e.visit.status !== 'cancelled';
			if (filter === 'called') return ['called', 'in_exam', 'skipped'].includes(e.visit.status);
			return e.visit.status === filter;
		})
	);
	const nextUp = $derived(
		entries.find((e) => e.visit.status === 'ready') ??
			entries.find((e) => e.visit.status === 'waiting') ??
			null
	);

	function emptyVitals() {
		return {
			systolic: '',
			diastolic: '',
			pulse: '',
			respiratory_rate: '',
			temperature: '',
			oxygen_saturation: '',
			weight: '',
			height: '',
			pain_score: '',
			note: ''
		};
	}

	async function load() {
		if (!unitId) return;
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/queue', {
			params: {
				path: { facility_id },
				query: { unit_id: unitId, practitioner_id: practitionerId || undefined }
			}
		});
		if (data) entries = data.items;
		else failure = errorText(error);
	}

	onMount(() => {
		void (async () => {
			const [u, s] = await Promise.all([
				activeUnits(facility_id, 'outpatient'),
				api.GET('/api/v1/facilities/{facility_id}/schedules', {
					params: { path: { facility_id }, query: { today: true } }
				})
			]);
			units = u.units;
			schedules = s.data?.items ?? [];
			const saved = localStorage.getItem(STORAGE);
			unitId = units.find((x) => x.id === saved)?.id ?? units[0]?.id ?? '';
		})();
		return connectEvents(
			{
				onEvent: (e) => {
					if (e.name !== 'queue.changed') return;
					const data = e.data as { unit_id?: string };
					if (data.unit_id === unitId) void load();
				},
				onReconnect: () => void load()
			},
			`/api/v1/facilities/${facility_id}/queue/events`
		);
	});

	$effect(() => {
		if (unitId) localStorage.setItem(STORAGE, unitId);
		void practitionerId;
		void load();
	});

	async function act(path: 'call' | 'skip' | 'start' | 'finish', visit_id: string) {
		failure = null;
		busy = `${path}:${visit_id}`;
		const params = { params: { path: { facility_id, visit_id } } };
		const { error } =
			path === 'call'
				? await api.POST('/api/v1/facilities/{facility_id}/visits/{visit_id}/call', params)
				: path === 'skip'
					? await api.POST('/api/v1/facilities/{facility_id}/visits/{visit_id}/skip', params)
					: path === 'start'
						? await api.POST('/api/v1/facilities/{facility_id}/visits/{visit_id}/start', params)
						: await api.POST('/api/v1/facilities/{facility_id}/visits/{visit_id}/finish', params);
		busy = null;
		if (error) failure = errorText(error);
		else if (path === 'start' && session.can('emr.record.read')) {
			goto(resolve('/(app)/exam/[visitId]', { visitId: visit_id }));
			return;
		}
		await load();
	}

	async function callNext() {
		failure = null;
		busy = 'next';
		const { error } = await api.POST('/api/v1/facilities/{facility_id}/queue/call-next', {
			params: { path: { facility_id } },
			body: { unit_id: unitId, practitioner_id: practitionerId || undefined }
		});
		busy = null;
		if (error) failure = errorText(error);
		await load();
	}

	function num(v: string): number | undefined {
		const n = readNumber(v);
		return n === undefined ? undefined : Math.round(n);
	}
	function dec(v: string): string | undefined {
		const x = v.trim().replace(',', '.');
		return x === '' ? undefined : x;
	}

	async function saveVitals(e: SubmitEvent) {
		e.preventDefault();
		if (!triage) return;
		failure = null;
		vitalErrors = Object.fromEntries(
			Object.entries(vitals)
				.filter(([field, v]) => field !== 'note' && Number.isNaN(readNumber(v)))
				.map(([field]) => [field, 'Isi dengan angka.'])
		);
		if (Object.keys(vitalErrors).length > 0) return;
		busy = 'vitals';
		const { error } = await api.POST('/api/v1/facilities/{facility_id}/visits/{visit_id}/vitals', {
			params: { path: { facility_id, visit_id: triage.visit.id } },
			body: {
				systolic: num(vitals.systolic),
				diastolic: num(vitals.diastolic),
				pulse: num(vitals.pulse),
				respiratory_rate: num(vitals.respiratory_rate),
				temperature: dec(vitals.temperature),
				oxygen_saturation: num(vitals.oxygen_saturation),
				weight: dec(vitals.weight),
				height: dec(vitals.height),
				pain_score: num(vitals.pain_score),
				note: vitals.note || undefined
			}
		});
		busy = null;
		if (error) {
			const field = (error as { error?: { params?: { field?: string } } }).error?.params?.field;
			if (field) vitalErrors = { [field]: errorText(error, { bare: true }) };
			else failure = errorText(error);
			return;
		}
		triage = null;
		await load();
	}

	function openTriage(e: Entry) {
		triage = e;
		failure = null;
		vitalErrors = {};
		const v = e.vitals;
		vitals = v
			? {
					systolic: v.systolic?.toString() ?? '',
					diastolic: v.diastolic?.toString() ?? '',
					pulse: v.pulse?.toString() ?? '',
					respiratory_rate: v.respiratory_rate?.toString() ?? '',
					temperature: v.temperature ?? '',
					oxygen_saturation: v.oxygen_saturation?.toString() ?? '',
					weight: v.weight ?? '',
					height: v.height ?? '',
					pain_score: v.pain_score?.toString() ?? '',
					note: v.note ?? ''
				}
			: emptyVitals();
	}

	function vitalsText(e: Entry) {
		const v = e.vitals;
		if (!v) return 'Belum diukur';
		const bp = v.systolic != null ? `${v.systolic}/${v.diastolic}` : '-';
		return `${bp} · ${v.pulse ?? '-'}`;
	}

	function tone(status: string) {
		if (status === 'ready') return 'success' as const;
		if (status === 'called' || status === 'in_exam') return 'primary' as const;
		if (status === 'skipped' || status === 'cancelled') return 'danger' as const;
		return 'neutral' as const;
	}

	const vitalFields = [
		['systolic', 'Sistolik (mmHg)'],
		['diastolic', 'Diastolik (mmHg)'],
		['pulse', 'Nadi (x/menit)'],
		['respiratory_rate', 'Napas (x/menit)'],
		['temperature', 'Suhu (°C)'],
		['oxygen_saturation', 'SpO2 (%)'],
		['weight', 'Berat (kg)'],
		['height', 'Tinggi (cm)'],
		['pain_score', 'Skala nyeri (0–10)']
	] as const;
</script>

<div class="flex flex-wrap items-end justify-between gap-x-6 gap-y-3">
	<div class="grid gap-1">
		<p class="text-sm text-muted-foreground">
			Rawat jalan › {unit?.name ?? 'Poli'}{#each doctors
				.filter((d) => !practitionerId || d.employee_id === practitionerId)
				.slice(0, 1) as d (d.id)}
				· {d.employee_name} · {d.starts_at}–{d.ends_at}{/each}
		</p>
		<h1 class="text-3xl font-extrabold tracking-tight">
			{counts.waiting} pasien menunggu, {counts.ready} siap diperiksa
		</h1>
	</div>
	<div class="flex flex-wrap gap-3">
		<Field label="Poli" id="unit">
			<Select id="unit" bind:value={unitId} class="min-w-52">
				{#each units as u (u.id)}<option value={u.id}>{u.name}</option>{/each}
			</Select>
		</Field>
		<Field label="Dokter" id="doctor">
			<Select id="doctor" bind:value={practitionerId} class="min-w-52">
				<option value="">Semua dokter</option>
				{#each doctors as d (d.id)}<option value={d.employee_id}>{d.employee_name}</option>{/each}
			</Select>
		</Field>
	</div>
</div>

<FormError message={triage ? null : failure} />

{#if unit && canQueue}<CallVoiceToggle {unit} />{/if}

{#if units.length === 0}
	<Card><p class="text-sm text-muted-foreground">Belum ada poli rawat jalan yang aktif.</p></Card>
{:else}
	<section
		class="flex flex-wrap items-center justify-between gap-4 rounded-xl border border-primary/30 bg-secondary/40 p-5"
		aria-live="polite"
	>
		{#if calling}
			<div class="flex flex-wrap items-center gap-5">
				<div class="grid">
					<span class="text-sm text-muted-foreground">
						{calling.visit.status === 'in_exam' ? 'Sedang diperiksa' : 'Sedang dipanggil'}
					</span>
					<span class="font-heading text-5xl font-extrabold text-primary tabular-nums">
						{calling.visit.queue_code}
					</span>
				</div>
				<div class="grid gap-0.5">
					<span class="text-lg font-bold">{calling.visit.patient_name}</span>
					<span class="text-sm text-muted-foreground">
						{sexShort(calling.visit.sex)} · {calling.visit.age_years} th · {t(
							`payer.${calling.visit.payer}`
						)}
					</span>
					<span class="text-sm text-muted-foreground">
						Dipanggil {calling.visit.call_count} kali
					</span>
				</div>
			</div>
			{#if canQueue}
				<div class="flex flex-wrap gap-2">
					{#if calling.visit.status === 'called'}
						<Button
							variant="outline"
							loading={busy === `call:${calling.visit.id}`}
							onclick={() => act('call', calling.visit.id)}
						>
							Panggil ulang
						</Button>
						<Button
							variant="outline"
							loading={busy === `skip:${calling.visit.id}`}
							onclick={() => act('skip', calling.visit.id)}
						>
							Lewati
						</Button>
						<Button
							loading={busy === `start:${calling.visit.id}`}
							onclick={() => act('start', calling.visit.id)}
						>
							Mulai periksa
						</Button>
					{:else}
						<Button
							loading={busy === `finish:${calling.visit.id}`}
							onclick={() => act('finish', calling.visit.id)}
						>
							Selesai periksa
						</Button>
						{#if session.can('emr.record.read')}
							<Button
								variant="outline"
								href={resolve('/(app)/exam/[visitId]', { visitId: calling.visit.id })}
							>
								Buka rekam medis
							</Button>
						{/if}
					{/if}
				</div>
			{/if}
		{:else}
			<p class="text-muted-foreground">Belum ada pasien yang dipanggil.</p>
		{/if}
	</section>

	<div class="flex flex-wrap items-center justify-between gap-3">
		<Tabs.Root bind:value={() => filter, (v) => (filter = v as typeof filter)}>
			<Tabs.List aria-label="Saring status" class="flex-wrap group-data-horizontal/tabs:h-auto">
				{#each [['all', 'Semua'], ['waiting', 'Menunggu'], ['ready', 'Siap diperiksa'], ['called', 'Dipanggil'], ['finished', 'Selesai']] as [key, label] (key)}
					<Tabs.Trigger value={key} class="gap-2 px-3">
						{label}
						<span class="tabular-nums">{counts[key as keyof typeof counts]}</span>
					</Tabs.Trigger>
				{/each}
			</Tabs.List>
		</Tabs.Root>
		{#if canQueue}
			<Button onclick={callNext} loading={busy === 'next'} disabled={!nextUp}>
				{nextUp ? `Panggil berikutnya: ${nextUp.visit.queue_code}` : 'Antrean kosong'}
			</Button>
		{/if}
	</div>

	<Card>
		<div class="overflow-x-auto">
			<Table.Root class="w-full text-left text-sm">
				<Table.Header class="border-b text-muted-foreground">
					<Table.Row>
						{#each ['No.', 'Pasien', 'Penjamin', 'Daftar', 'TD · nadi', 'Status', 'Aksi'] as c (c)}
							<Table.Head class="px-3 py-2 font-medium">{c}</Table.Head>
						{/each}
					</Table.Row>
				</Table.Header>
				<Table.Body class="divide-y">
					{#each shown as e (e.visit.id)}
						<Table.Row class="hover:bg-muted/50">
							<Table.Cell class="px-3 py-2 font-mono font-semibold">
								{e.visit.queue_code}
							</Table.Cell>
							<Table.Cell class="px-3 py-2">
								<span class="font-semibold">{e.visit.patient_name}</span>
								<span class="block text-xs text-muted-foreground">
									{e.visit.mrn} · {sexShort(e.visit.sex)} · {e.visit.age_years} th
								</span>
							</Table.Cell>
							<Table.Cell class="px-3 py-2">{t(`payer.${e.visit.payer}`)}</Table.Cell>
							<Table.Cell class="px-3 py-2 tabular-nums">
								{formatTime(e.visit.registered_at)}
							</Table.Cell>
							<Table.Cell class="px-3 py-2 tabular-nums {e.vitals ? '' : 'text-muted-foreground'}">
								{vitalsText(e)}
							</Table.Cell>
							<Table.Cell class="px-3 py-2">
								<Badge tone={tone(e.visit.status)}>{t(`visit.status.${e.visit.status}`)}</Badge>
							</Table.Cell>
							<Table.Cell class="px-3 py-2">
								<div class="flex flex-wrap gap-1">
									{#if canVitals && ['waiting', 'ready', 'called', 'in_exam'].includes(e.visit.status)}
										<Button size="sm" variant="outline" onclick={() => openTriage(e)}>
											{e.vitals ? 'Ubah TTV' : 'Ukur TTV'}
										</Button>
									{/if}
									{#if canScreen}
										<Button
											size="sm"
											variant="outline"
											href={resolve('/(app)/forms/visit/[visitId]', { visitId: e.visit.id })}
										>
											Formulir
										</Button>
									{/if}
									{#if canQueue && ['waiting', 'ready', 'skipped'].includes(e.visit.status)}
										<Button
											size="sm"
											variant="ghost"
											loading={busy === `call:${e.visit.id}`}
											onclick={() => act('call', e.visit.id)}
										>
											Panggil
										</Button>
									{/if}
								</div>
							</Table.Cell>
						</Table.Row>
					{:else}
						<Table.Row>
							<Table.Cell colspan={7} class="px-3 py-6 text-center text-muted-foreground">
								Belum ada pasien di antrean ini.
							</Table.Cell>
						</Table.Row>
					{/each}
				</Table.Body>
			</Table.Root>
		</div>
		<p class="mt-3 text-xs text-muted-foreground">
			Status antrean ikut tampil di kiosk dan layar ruang tunggu secara langsung. TD · nadi diisi
			perawat saat triase.
		</p>
	</Card>
{/if}

<Dialog
	open={!!triage}
	title={triage ? `Tanda vital ${triage.visit.queue_code} · ${triage.visit.patient_name}` : ''}
	description="Isi yang diukur saja. Perubahan disimpan sebagai entri baru; entri lama tetap tersimpan."
	size="lg"
	error={failure}
	onclose={() => {
		triage = null;
		failure = null;
	}}
>
	<form class="grid gap-4" onsubmit={saveVitals} novalidate>
		<div class="grid gap-3 sm:grid-cols-3">
			{#each vitalFields as [key, label] (key)}
				<Field {label} id="v_{key}" error={vitalErrors[key]}>
					<Input
						id="v_{key}"
						bind:value={vitals[key]}
						inputmode="decimal"
						class="tabular-nums"
						invalid={!!vitalErrors[key]}
					/>
				</Field>
			{/each}
		</div>
		<Field label="Catatan triase" id="v_note">
			<Input id="v_note" bind:value={vitals.note} />
		</Field>
		<FormActions loading={busy === 'vitals'} oncancel={() => (triage = null)} />
	</form>
</Dialog>
