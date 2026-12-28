<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Books an operation for an inpatient, or for the visit it was opened from. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
	import { Dialog, Field, Input, Select, Textarea } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import { given } from '#lib/forms.js';
	import { session } from '#lib/session.svelte.js';

	let {
		theatres,
		doctors,
		tariffs,
		onbooked
	}: {
		/** The theatres in use. */
		theatres: Schemas['Theatre'][];
		doctors: Schemas['Employee'][];
		tariffs: Schemas['Tariff'][];
		onbooked: (booking: Schemas['SurgeryBooking']) => void;
	} = $props();

	const facility_id = session.facilityId!;
	let open = $state(false);
	let failure = $state<string | null>(null);
	let busy = $state(false);
	let admissions = $state<Schemas['Admission'][]>([]);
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

	/** Opens an empty form, for a visit when one is given. */
	export async function start(visit_id = '') {
		form = { ...emptyForm, visit_id, theatre_id: theatres[0]?.id ?? '' };
		failure = null;
		open = true;
		const { data } = await api.GET('/api/v1/facilities/{facility_id}/inpatient/admissions', {
			params: { path: { facility_id }, query: {} }
		});
		admissions = data?.items ?? [];
	}

	function close() {
		open = false;
		failure = null;
	}

	async function book(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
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
				anaesthetist_id: given(form.anaesthetist_id),
				anaesthesia: form.anaesthesia,
				asa_class: form.asa_class === '' ? undefined : Number(form.asa_class),
				asa_emergency: form.asa_emergency,
				tariff_id: given(form.tariff_id),
				note: given(form.note)
			}
		});
		busy = false;
		if (data) {
			close();
			onbooked(data);
		} else failure = errorText(error);
	}
</script>

<Dialog
	{open}
	title="Jadwalkan operasi"
	description="Untuk pasien rawat inap yang sedang dirawat, atau kunjungan yang dibuka dari IGD."
	size="lg"
	error={failure}
	onclose={close}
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
					{#each theatres as x (x.id)}<option value={x.id}>{x.name}</option>{/each}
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
		<FormActions label="Simpan jadwal" loading={busy} oncancel={close} />
	</form>
</Dialog>
