<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Emergency department (IGD): arrivals, also of patients without identity,
     the board ordered by triage level, triage with vital signs, and the
     disposition that ends the visit. The examination itself is the usual
     medical record. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
	import { Badge, Button, Card, Field, Select } from '@rosela/ui';
	import { onMount } from 'svelte';
	import { api } from '#lib/api.js';
	import { poll } from '#lib/browser.js';
	import FormError from '#lib/components/form-error.svelte';
	import { formatTime } from '#lib/format.js';
	import { activeDoctors, activeUnits } from '#lib/reference.js';
	import { session } from '#lib/session.svelte.js';
	import ArrivalDialog from './arrival-dialog.svelte';
	import DispositionDialog from './disposition-dialog.svelte';
	import { levelTone } from './triage.js';
	import TriageDialog from './triage-dialog.svelte';
	import VisitDetails from './visit-details.svelte';

	type Visit = Schemas['EmergencyVisit'];
	const facility_id = session.facilityId!;
	const canArrive = session.can('emergency.arrival.register');

	let units = $state<Schemas['Unit'][]>([]);
	let doctors = $state<Schemas['Employee'][]>([]);
	let unitId = $state('');
	let recent = $state(false);
	let board = $state<Visit[]>([]);
	let current = $state<Visit | null>(null);
	let failure = $state<string | null>(null);
	let now = $state(Date.now());

	let arrivalDialog = $state<ReturnType<typeof ArrivalDialog>>();
	let triageDialog = $state<ReturnType<typeof TriageDialog>>();
	let dispositionDialog = $state<ReturnType<typeof DispositionDialog>>();

	onMount(() => {
		(async () => {
			const [u, d] = await Promise.all([
				activeUnits(facility_id, 'emergency'),
				activeDoctors(facility_id)
			]);
			units = u.units;
			unitId = units[0]?.id ?? '';
			doctors = d;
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
		return poll(loadBoard);
	});

	function minutesSince(iso: string) {
		return Math.max(0, Math.floor((now - new Date(iso).getTime()) / 60_000));
	}

	async function saved(visit: Visit) {
		current = visit;
		await loadBoard();
	}

	async function open(visit_id: string) {
		const res = await api.GET('/api/v1/facilities/{facility_id}/emergency/visits/{visit_id}', {
			params: { path: { facility_id, visit_id } }
		});
		if (res.data) current = res.data;
		else failure = errorText(res.error);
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
		{#if canArrive && unitId}
			<Button
				size="sm"
				onclick={() => {
					failure = null;
					arrivalDialog?.start();
				}}
			>
				Pasien datang
			</Button>
		{/if}
	</div>
</div>

<FormError message={failure} />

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
					<Button
						variant="ghost"
						class="h-auto justify-stretch text-left font-normal whitespace-normal grid w-full gap-0.5 rounded-md px-3 py-2 text-left text-sm hover:bg-muted {current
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
					</Button>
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
			<VisitDetails
				{current}
				ontriage={() => {
					failure = null;
					triageDialog?.start(current!);
				}}
				ondispose={() => {
					failure = null;
					dispositionDialog?.start(current!);
				}}
			/>
		{:else}
			<Card>
				<p class="text-sm text-muted-foreground">Pilih pasien di daftar.</p>
			</Card>
		{/if}
	</section>
</div>

<ArrivalDialog bind:this={arrivalDialog} {unitId} {doctors} onsaved={saved} />
<TriageDialog bind:this={triageDialog} onsaved={saved} />
<DispositionDialog bind:this={dispositionDialog} {doctors} onsaved={saved} />
