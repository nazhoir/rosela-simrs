<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Makes an appointment, or moves one: who comes, on which day, to which
     polyclinic and doctor. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
	import { Button, Dialog, Field, Input, Select, Textarea } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import PatientSearch from '#lib/components/patient-search.svelte';
	import { given } from '#lib/forms.js';
	import { today } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';

	let {
		units,
		current,
		day,
		onclose,
		onsaved
	}: {
		units: Schemas['Unit'][];
		/** The appointment to move, or null for a new one. */
		current: Schemas['Appointment'] | null;
		day: string;
		onclose: () => void;
		onsaved: (a: Schemas['Appointment']) => void;
	} = $props();

	const facility_id = session.facilityId!;
	// svelte-ignore state_referenced_locally
	let patient = $state<{ id: string; label: string } | null>(
		current?.patient_id
			? { id: current.patient_id, label: `${current.full_name} · ${current.mrn}` }
			: null
	);
	// svelte-ignore state_referenced_locally
	let form = $state({
		full_name: current && !current.patient_id ? current.full_name : '',
		phone: current?.phone ?? '',
		unit_id: current?.unit_id ?? units[0]?.id ?? '',
		schedule_id: current?.schedule_id ?? '',
		day: current?.day ?? day,
		payer: current?.payer ?? ('self_pay' as Schemas['Payer']),
		note: current?.note ?? ''
	});
	let schedules = $state<Schemas['Schedule'][]>([]);
	let q = $state('');
	let results = $state<Schemas['PatientSummary'][]>([]);
	let failure = $state<string | null>(null);
	let busy = $state(false);

	const choices = $derived(schedules.filter((s) => s.unit_id === form.unit_id));

	$effect(() => {
		const day = form.day;
		if (!day) return;
		api
			.GET('/api/v1/facilities/{facility_id}/schedules', {
				params: { path: { facility_id }, query: { day } }
			})
			.then(({ data }) => {
				if (day === form.day) schedules = data?.items ?? [];
			});
	});
	$effect(() => {
		// The doctor chosen practises in this unit on this day, or none is.
		if (schedules.length && !choices.some((s) => s.id === form.schedule_id))
			form.schedule_id = choices.find((s) => left(s) !== 0)?.id ?? '';
	});

	/** Places left; undefined without a quota. */
	function left(s: Schemas['Schedule']): number | undefined {
		if (s.quota == null) return undefined;
		const own = current?.schedule_id === s.id && current?.day === form.day ? 1 : 0;
		return Math.max(0, s.quota - s.booked + own);
	}

	async function save(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const body = {
			patient_id: patient?.id,
			full_name: patient ? undefined : given(form.full_name),
			phone: given(form.phone),
			unit_id: form.unit_id,
			schedule_id: form.schedule_id || undefined,
			day: form.day,
			payer: form.payer,
			note: given(form.note)
		};
		const { data, error } = current
			? await api.PUT('/api/v1/facilities/{facility_id}/appointments/{appointment_id}', {
					params: { path: { facility_id, appointment_id: current.id } },
					body
				})
			: await api.POST('/api/v1/facilities/{facility_id}/appointments', {
					params: { path: { facility_id } },
					body
				});
		busy = false;
		if (data) onsaved(data);
		else failure = errorText(error);
	}
</script>

<Dialog
	open
	title={current ? 'Ubah janji temu' : 'Janji temu baru'}
	size="lg"
	error={failure}
	{onclose}
>
	<div class="grid gap-4">
		{#if patient}
			<p class="flex flex-wrap items-center justify-between gap-2 rounded-lg border px-4 py-2">
				<strong>{patient.label}</strong>
				{#if !current?.patient_id}
					<Button size="sm" variant="ghost" onclick={() => (patient = null)}>Ganti pasien</Button>
				{/if}
			</p>
		{:else}
			<PatientSearch
				bind:q
				bind:results
				onpick={(p) => {
					patient = { id: p.id, label: `${p.full_name} · ${p.mrn}` };
					results = [];
				}}
				onerror={(m) => (failure = m)}
			/>
		{/if}
		<form class="grid gap-4" onsubmit={save}>
			<div class="grid gap-3 sm:grid-cols-2">
				{#if !patient}
					<Field
						label="Nama pasien baru"
						id="full_name"
						hint="Untuk yang belum pernah terdaftar. Identitas lengkapnya diisi saat datang."
					>
						<Input id="full_name" maxlength={200} bind:value={form.full_name} />
					</Field>
				{/if}
				<Field label="Nomor HP" id="phone">
					<Input id="phone" inputmode="tel" bind:value={form.phone} />
				</Field>
				<Field label="Tanggal" id="day">
					<Input id="day" type="date" min={today()} bind:value={form.day} />
				</Field>
				<Field label="Poli" id="unit">
					<Select id="unit" bind:value={form.unit_id}>
						{#each units as u (u.id)}<option value={u.id}>{u.name}</option>{/each}
					</Select>
				</Field>
				<Field
					label="Dokter"
					id="schedule"
					hint={choices.length ? undefined : 'Tidak ada jadwal dokter di poli ini pada hari itu.'}
				>
					<Select id="schedule" bind:value={form.schedule_id}>
						<option value="">Tanpa dokter</option>
						{#each choices as s (s.id)}
							<option value={s.id} disabled={left(s) === 0}>
								{s.employee_name}, {s.starts_at}–{s.ends_at}{left(s) === undefined
									? ''
									: `, sisa ${left(s)}`}
							</option>
						{/each}
					</Select>
				</Field>
				<Field label="Cara bayar" id="payer">
					<Select id="payer" bind:value={form.payer}>
						<option value="self_pay">{t('payer.self_pay')}</option>
						<option value="bpjs">{t('payer.bpjs')}</option>
					</Select>
				</Field>
			</div>
			<Field label="Catatan (opsional)" id="note">
				<Textarea id="note" rows={2} maxlength={500} bind:value={form.note} />
			</Field>
			<FormActions
				loading={busy}
				disabled={!form.unit_id || !form.day || (!patient && !form.full_name.trim())}
				oncancel={onclose}
			/>
		</form>
	</div>
</Dialog>
