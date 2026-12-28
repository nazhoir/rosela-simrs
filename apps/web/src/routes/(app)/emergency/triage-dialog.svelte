<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Triage of an emergency patient, with vital signs when they were measured. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
	import { Button, Dialog, Field, Input, Textarea } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import { readNumber } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';

	type Visit = Schemas['EmergencyVisit'];
	let { onsaved }: { onsaved: (visit: Visit) => void } = $props();

	const canVitals = session.can('emr.vital.record');
	const facility_id = session.facilityId!;
	let open = $state(false);
	let failure = $state<string | null>(null);
	let busy = $state(false);
	let current = $state<Visit | null>(null);
	let triage = $state({ level: 0, note: '' });
	const emptyVitals = {
		systolic: '',
		diastolic: '',
		pulse: '',
		respiratory_rate: '',
		temperature: '',
		oxygen_saturation: ''
	};
	let vitals = $state({ ...emptyVitals });

	export function start(visit: Visit) {
		current = visit;
		triage = { level: visit.triage_level ?? 0, note: '' };
		vitals = { ...emptyVitals };
		failure = null;
		open = true;
	}

	function close() {
		open = false;
		failure = null;
	}

	async function saveTriage(e: SubmitEvent) {
		e.preventDefault();
		if (!current) return;
		if (Object.values(vitals).some((v) => Number.isNaN(readNumber(v)))) {
			failure = 'Isi tanda vital dengan angka.';
			return;
		}
		busy = true;
		const visit_id = current.visit.id;
		const measured = Object.values(vitals).some((v) => v.trim() !== '');
		if (measured && canVitals) {
			const { error } = await api.POST(
				'/api/v1/facilities/{facility_id}/visits/{visit_id}/vitals',
				{
					params: { path: { facility_id, visit_id } },
					body: {
						systolic: readNumber(vitals.systolic),
						diastolic: readNumber(vitals.diastolic),
						pulse: readNumber(vitals.pulse),
						respiratory_rate: readNumber(vitals.respiratory_rate),
						temperature: vitals.temperature.trim()
							? vitals.temperature.replace(',', '.')
							: undefined,
						oxygen_saturation: readNumber(vitals.oxygen_saturation)
					}
				}
			);
			if (error) {
				busy = false;
				failure = errorText(error);
				return;
			}
		}
		const { data, error } = await api.POST(
			'/api/v1/facilities/{facility_id}/emergency/visits/{visit_id}/triage',
			{
				params: { path: { facility_id, visit_id } },
				body: { level: triage.level, note: triage.note || undefined }
			}
		);
		busy = false;
		if (data) {
			close();
			onsaved(data);
		} else failure = errorText(error);
	}
</script>

<Dialog
	{open}
	title="Triase"
	description={current ? `${current.visit.patient_name} · No. RM ${current.visit.mrn}` : undefined}
	size="lg"
	error={failure}
	onclose={close}
>
	<form class="grid gap-3" onsubmit={saveTriage}>
		<div class="flex flex-wrap gap-1.5" role="group" aria-label="Level triase">
			{#each [1, 2, 3, 4, 5] as l (l)}
				<Button
					size="sm"
					variant={triage.level === l ? 'default' : 'outline'}
					onclick={() => (triage.level = l)}
				>
					{l}
					{t(`emergency.triage.${l}`)}
				</Button>
			{/each}
		</div>
		{#if canVitals}
			<div class="grid gap-3 sm:grid-cols-3">
				<Field label="Sistolik (mmHg)" id="sys">
					<Input id="sys" inputmode="numeric" bind:value={vitals.systolic} />
				</Field>
				<Field label="Diastolik (mmHg)" id="dia">
					<Input id="dia" inputmode="numeric" bind:value={vitals.diastolic} />
				</Field>
				<Field label="Nadi (/menit)" id="pulse">
					<Input id="pulse" inputmode="numeric" bind:value={vitals.pulse} />
				</Field>
				<Field label="Napas (/menit)" id="rr">
					<Input id="rr" inputmode="numeric" bind:value={vitals.respiratory_rate} />
				</Field>
				<Field label="Suhu (°C)" id="temp">
					<Input id="temp" inputmode="decimal" bind:value={vitals.temperature} />
				</Field>
				<Field label="SpO₂ (%)" id="spo2">
					<Input id="spo2" inputmode="numeric" bind:value={vitals.oxygen_saturation} />
				</Field>
			</div>
		{/if}
		<Field label="Catatan (misalnya GCS, keadaan umum)" id="triage-note">
			<Textarea id="triage-note" rows={2} bind:value={triage.note} />
		</Field>
		<FormActions
			label="Simpan triase"
			loading={busy}
			disabled={triage.level === 0}
			oncancel={close}
		/>
	</form>
</Dialog>
