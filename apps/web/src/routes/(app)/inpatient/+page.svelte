<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Inpatient care: the bed board by ward and room, patients waiting for a
     bed from the emergency department, admission, moving between beds, the
     attending doctor (DPJP) and the discharge with its summary (resume
     medis). The record of the stay is the usual medical record. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatDateTime, t } from '@rosela/i18n';
	import { Badge, Button, Card, Field, Select } from '@rosela/ui';
	import { onMount } from 'svelte';
	import { api } from '#lib/api.js';
	import { poll } from '#lib/browser.js';
	import FormError from '#lib/components/form-error.svelte';
	import ViewSwitch from '#lib/components/view-switch.svelte';
	import { sexShort } from '#lib/format.js';
	import { activeDoctors, activeUnits } from '#lib/reference.js';
	import { session } from '#lib/session.svelte.js';
	import AdmissionDialog from './admission-dialog.svelte';
	import BedBoard from './bed-board.svelte';
	import StayDetails from './stay-details.svelte';
	import StayDialog from './stay-dialog.svelte';

	type BoardBed = Schemas['BoardBed'];
	type Admission = Schemas['Admission'];
	const facility_id = session.facilityId!;
	const canAdmit = session.can('inpatient.admission.manage');

	let wards = $state<Schemas['Unit'][]>([]);
	let doctors = $state<Schemas['Employee'][]>([]);
	let wardId = $state('');
	const views = [
		['board', 'Peta tempat tidur'],
		['census', 'Daftar pasien']
	] as const;
	let tab = $state<'board' | 'census'>('board');
	let recent = $state(false);
	let beds = $state<BoardBed[]>([]);
	let census = $state<Admission[]>([]);
	let pending = $state<Schemas['PendingAdmission'][]>([]);
	let availability = $state<Schemas['BedAvailability'][]>([]);
	let current = $state<Admission | null>(null);
	let failure = $state<string | null>(null);

	let admissionDialog = $state<ReturnType<typeof AdmissionDialog>>();
	let stayDialog = $state<ReturnType<typeof StayDialog>>();

	const freeBeds = $derived(beds.filter((b) => b.status === 'available'));
	const counts = $derived({
		available: beds.filter((b) => b.status === 'available').length,
		occupied: beds.filter((b) => b.status === 'occupied').length,
		other: beds.filter((b) => b.status === 'cleaning' || b.status === 'maintenance').length
	});

	onMount(async () => {
		const [u, d] = await Promise.all([
			activeUnits(facility_id, 'inpatient'),
			activeDoctors(facility_id)
		]);
		wards = u.units;
		doctors = d;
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
		return poll(reload);
	});

	async function open(visit_id: string) {
		const { data, error } = await api.GET(
			'/api/v1/facilities/{facility_id}/inpatient/admissions/{visit_id}',
			{ params: { path: { facility_id, visit_id } } }
		);
		if (data) {
			current = data;
		} else failure = errorText(error);
	}

	function startAdmission(pending?: Schemas['PendingAdmission']) {
		failure = null;
		admissionDialog?.start(pending);
	}

	async function saved(admission: Admission) {
		current = admission;
		await reload();
	}

	async function cleaned(b: BoardBed) {
		const { error } = await api.PUT('/api/v1/facilities/{facility_id}/inpatient/beds/{bed_id}', {
			params: { path: { facility_id, bed_id: b.bed_id } },
			body: { status: 'available' }
		});
		if (error) failure = errorText(error);
		await reload();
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
		<ViewSwitch {views} bind:value={tab} label="Tampilan" />
		{#if canAdmit}
			<Button size="sm" onclick={() => startAdmission()}>Pasien masuk</Button>
		{/if}
	</div>
</div>

<FormError message={failure} />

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
						{#if canAdmit}
							<Button size="sm" variant="outline" onclick={() => startAdmission(p)}>Terima</Button>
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
			<BedBoard {beds} selected={current?.visit.id} {canAdmit} onopen={open} oncleaned={cleaned} />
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
							<Button
								variant="ghost"
								class="h-auto justify-stretch text-left font-normal whitespace-normal grid w-full gap-0.5 rounded-md px-3 py-2 text-left text-sm hover:bg-muted"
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
							</Button>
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
			<StayDetails
				{current}
				onaction={(action) => {
					failure = null;
					stayDialog?.start(action, current!);
				}}
			/>
		{:else}
			<Card>
				<p class="text-sm text-muted-foreground">
					Pilih tempat tidur yang terisi atau pasien di daftar.
				</p>
			</Card>
		{/if}
	</section>
</div>

<AdmissionDialog bind:this={admissionDialog} {freeBeds} {doctors} onadmitted={saved} />
<StayDialog bind:this={stayDialog} {freeBeds} {doctors} onsaved={saved} />
