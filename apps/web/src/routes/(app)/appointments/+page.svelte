<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Appointments: who comes on a day, made at the desk or by phone. When the
     patient is here, one press gives the queue number. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { patientForm } from '@rosela/forms';
	import { errorText, t } from '@rosela/i18n';
	import {
		Alert,
		Badge,
		Button,
		Card,
		DataTable,
		Dialog,
		Field,
		Input,
		Select,
		Table
	} from '@rosela/ui';
	import { onMount } from 'svelte';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import PatientForm, { emptyPatient } from '#lib/components/patient-form.svelte';
	import PatientSearch from '#lib/components/patient-search.svelte';
	import ReasonDialog from '#lib/components/reason-dialog.svelte';
	import { validate } from '#lib/forms.js';
	import { formatDate, today } from '#lib/format.js';
	import { activeUnits } from '#lib/reference.js';
	import { session } from '#lib/session.svelte.js';
	import AppointmentDialog from './appointment-dialog.svelte';

	type Appointment = Schemas['Appointment'];
	const facility_id = session.facilityId!;
	const canManage = session.can('visit.visit.manage');
	const canRegister = session.can('patient.patient.manage');
	const tones = {
		booked: 'primary',
		arrived: 'success',
		cancelled: 'neutral',
		absent: 'danger'
	} as const;

	let units = $state<Schemas['Unit'][]>([]);
	let items = $state<Appointment[]>([]);
	let from = $state(today());
	let to = $state(today());
	let unitId = $state('');
	let q = $state('');
	let failure = $state<string | null>(null);
	let editing = $state<{ current: Appointment | null } | null>(null);
	let cancelling = $state<Appointment | null>(null);
	let arrived = $state<Schemas['Visit'] | null>(null);
	let busy = $state('');
	/** The appointment of someone new, whose record is picked or made first. */
	let naming = $state<Appointment | null>(null);
	let search = $state('');
	let found = $state<Schemas['PatientSummary'][]>([]);
	let newPatient = $state(emptyPatient());
	let errors = $state<Record<string, string>>({});
	let nameFailure = $state<string | null>(null);

	onMount(async () => {
		units = (await activeUnits(facility_id, 'outpatient')).units;
	});

	async function load() {
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/appointments', {
			params: {
				path: { facility_id },
				query: {
					from,
					to: to < from ? from : to,
					unit_id: unitId || undefined,
					q: q.trim() || undefined
				}
			}
		});
		failure = error ? errorText(error) : null;
		if (data) items = data.items;
	}
	$effect(() => {
		void [from, to, unitId, q];
		const timer = setTimeout(load, 250);
		return () => clearTimeout(timer);
	});

	function arrive(a: Appointment) {
		arrived = null;
		if (a.patient_id) return register(a, undefined);
		naming = a;
		search = a.full_name;
		found = [];
		newPatient = { ...emptyPatient(), full_name: a.full_name, phone: a.phone ?? '' };
		errors = {};
		nameFailure = null;
	}

	async function register(a: Appointment, patient_id: string | undefined) {
		busy = a.id;
		const { data, error } = await api.POST(
			'/api/v1/facilities/{facility_id}/appointments/{appointment_id}/arrive',
			{ params: { path: { facility_id, appointment_id: a.id } }, body: { patient_id } }
		);
		busy = '';
		if (data) {
			arrived = data;
			naming = null;
			await load();
		} else if (naming) nameFailure = errorText(error);
		else failure = errorText(error);
	}

	async function addPatient(e: SubmitEvent) {
		e.preventDefault();
		if (!naming) return;
		const v = validate(patientForm, newPatient);
		errors = v.errors ?? {};
		if (!v.data) {
			nameFailure = 'Periksa isian yang ditandai.';
			return;
		}
		busy = naming.id;
		const { data, error } = await api.POST('/api/v1/facilities/{facility_id}/patients', {
			params: { path: { facility_id } },
			body: v.data
		});
		busy = '';
		if (data) await register(naming, data.id);
		else nameFailure = errorText(error);
	}

	async function cancel(reason: string) {
		const { error } = await api.POST(
			'/api/v1/facilities/{facility_id}/appointments/{appointment_id}/cancel',
			{ params: { path: { facility_id, appointment_id: cancelling!.id } }, body: { reason } }
		);
		if (error) return errorText(error);
		await load();
		return null;
	}
</script>

<div class="flex flex-wrap items-end justify-between gap-3">
	<div>
		<h1 class="text-2xl font-extrabold">{t('nav.appointments')}</h1>
		<p class="text-sm text-muted-foreground">
			Tempat di kuota dokter dipegang sejak janji dibuat. Nomor antrean keluar saat pasien datang.
		</p>
	</div>
	{#if canManage}
		<Button onclick={() => (editing = { current: null })} disabled={units.length === 0}>
			Janji temu baru
		</Button>
	{/if}
</div>

<FormError message={failure} />
{#if arrived}
	<Alert tone="success" role="status">
		{arrived.patient_name} terdaftar di {arrived.unit_name}. Nomor antrean
		<strong class="font-mono">{arrived.queue_code}</strong>.
	</Alert>
{/if}

<Card>
	<div class="mb-3 grid gap-3 sm:grid-cols-4">
		<Field label="Dari" id="from"><Input id="from" type="date" bind:value={from} /></Field>
		<Field label="Sampai" id="to"><Input id="to" type="date" bind:value={to} /></Field>
		<Field label="Poli" id="filter-unit">
			<Select id="filter-unit" bind:value={unitId}>
				<option value="">Semua</option>
				{#each units as u (u.id)}<option value={u.id}>{u.name}</option>{/each}
			</Select>
		</Field>
		<Field label="Cari" id="find">
			<Input id="find" bind:value={q} placeholder="Nama, No. RM atau nomor HP" />
		</Field>
	</div>
	<DataTable
		columns={['Tanggal', 'Pasien', 'Poli dan dokter', 'Cara bayar', 'Status', '']}
		rows={items}
		empty="Belum ada janji temu pada tanggal ini."
	>
		{#snippet row(a)}
			<Table.Cell class="px-3 py-2">{formatDate(a.day)}</Table.Cell>
			<Table.Cell class="px-3 py-2">
				<span class="font-medium">{a.full_name}</span>
				<span class="block text-xs text-muted-foreground">
					{a.mrn ?? 'Pasien baru'}{a.phone ? ` · ${a.phone}` : ''}
				</span>
				{#if a.note}<span class="block text-xs">{a.note}</span>{/if}
			</Table.Cell>
			<Table.Cell class="px-3 py-2">
				{a.unit_name}
				<span class="block text-xs text-muted-foreground">{a.practitioner_name ?? '-'}</span>
			</Table.Cell>
			<Table.Cell class="px-3 py-2">{t(`payer.${a.payer}`)}</Table.Cell>
			<Table.Cell class="px-3 py-2">
				<Badge tone={tones[a.status]}>{t(`visit.appointment.status.${a.status}`)}</Badge>
				{#if a.cancelled_reason}
					<span class="block text-xs text-muted-foreground">{a.cancelled_reason}</span>
				{/if}
			</Table.Cell>
			<Table.Cell class="px-3 py-2">
				{#if canManage && (a.status === 'booked' || a.status === 'absent')}
					<div class="flex flex-wrap justify-end gap-1.5">
						{#if a.day === today()}
							<Button size="sm" loading={busy === a.id} onclick={() => arrive(a)}>Datang</Button>
						{/if}
						<Button size="sm" variant="outline" onclick={() => (editing = { current: a })}>
							Ubah
						</Button>
						<Button size="sm" variant="ghost" onclick={() => (cancelling = a)}>Batalkan</Button>
					</div>
				{/if}
			</Table.Cell>
		{/snippet}
	</DataTable>
</Card>

{#if editing}
	<AppointmentDialog
		{units}
		current={editing.current}
		day={from < today() ? today() : from}
		onclose={() => (editing = null)}
		onsaved={(a) => {
			editing = null;
			// Show the day it was put on.
			if (a.day < from || a.day > to) from = to = a.day;
			else void load();
		}}
	/>
{/if}

{#if cancelling}
	<ReasonDialog
		title="Batalkan janji temu"
		description="{cancelling.full_name}, {formatDate(
			cancelling.day
		)}. Kabari pasien lewat nomor HP-nya."
		label="Batalkan janji temu"
		act={cancel}
		onclose={() => (cancelling = null)}
	/>
{/if}

<Dialog
	open={naming !== null}
	title="Data pasien untuk {naming?.full_name ?? ''}"
	description="Cari dulu, siapa tahu pasien pernah terdaftar."
	size="xl"
	error={nameFailure}
	onclose={() => (naming = null)}
>
	<div class="grid gap-6">
		<PatientSearch
			bind:q={search}
			bind:results={found}
			onpick={(p) => naming && register(naming, p.id)}
			onerror={(m) => (nameFailure = m)}
		/>
		{#if canRegister}
			<form class="grid gap-6 border-t pt-4" onsubmit={addPatient} novalidate>
				<PatientForm bind:value={newPatient} {errors} />
				<FormActions
					label="Daftarkan dan beri nomor"
					loading={busy !== ''}
					oncancel={() => (naming = null)}
				/>
			</form>
		{/if}
	</div>
</Dialog>
