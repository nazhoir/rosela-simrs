<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Notes that an examination was done, with the study in the PACS
     and the dose the modality stated. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
	import { Dialog, Field, Input, Select } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import { readNumber } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';

	type Order = Schemas['RadiologyOrder'];
	let { onsaved }: { onsaved: (order: Order) => void } = $props();

	const facility_id = session.facilityId!;
	let open = $state(false);
	let failure = $state<string | null>(null);
	let busy = $state(false);
	let current = $state<Order | null>(null);
	const units = ['mgy', 'mgy_cm', 'gy_cm2', 'mgy_cm2', 'msv'] as const;
	const empty = {
		study_instance_uid: '',
		note: '',
		tube_voltage: '',
		tube_charge: '',
		exposures: '',
		dose: '',
		dose_unit: 'mgy' as Schemas['DoseUnit']
	};
	let perform = $state({ ...empty });
	/** Ultrasound and magnetic resonance use no X-rays. */
	const xray = $derived(!['US', 'MR'].includes(current?.modality ?? ''));

	export function start(order: Order) {
		current = order;
		perform = { ...empty, study_instance_uid: order.study_instance_uid ?? '' };
		failure = null;
		open = true;
	}

	function close() {
		open = false;
		failure = null;
	}

	function exposure(): Schemas['Exposure'] {
		const decimal = (text: string) => {
			const v = readNumber(text);
			return v === undefined ? undefined : String(v);
		};
		const dose = decimal(perform.dose);
		return {
			tube_voltage: decimal(perform.tube_voltage),
			tube_charge: decimal(perform.tube_charge),
			exposures: readNumber(perform.exposures),
			dose,
			dose_unit: dose === undefined ? undefined : perform.dose_unit
		};
	}

	async function savePerform(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const { data, error } = await api.POST(
			'/api/v1/facilities/{facility_id}/radiology/orders/{order_id}/perform',
			{
				params: { path: { facility_id, order_id: current!.id } },
				body: {
					study_instance_uid: perform.study_instance_uid || undefined,
					note: perform.note || undefined,
					exposure: xray ? exposure() : undefined
				}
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
	title="Pemeriksaan dikerjakan"
	description={current ? `${current.patient_name} · ${current.exam_name}` : undefined}
	size="sm"
	error={failure}
	onclose={close}
>
	<form class="grid gap-4" onsubmit={savePerform} novalidate>
		<Field label="Study Instance UID (opsional)" id="uid">
			<Input id="uid" bind:value={perform.study_instance_uid} placeholder="1.2.840..." />
		</Field>
		{#if xray}
			<div class="grid grid-cols-2 gap-3">
				<Field label="Tegangan (kV)" id="tube_voltage">
					<Input id="tube_voltage" inputmode="decimal" bind:value={perform.tube_voltage} />
				</Field>
				<Field label="Arus waktu (mAs)" id="tube_charge">
					<Input id="tube_charge" inputmode="decimal" bind:value={perform.tube_charge} />
				</Field>
				<Field label="Jumlah pajanan" id="exposures">
					<Input id="exposures" inputmode="numeric" bind:value={perform.exposures} />
				</Field>
				<Field label="Dosis" id="dose">
					<Input id="dose" inputmode="decimal" bind:value={perform.dose} />
				</Field>
				<Field label="Satuan dosis" id="dose_unit">
					<Select id="dose_unit" bind:value={perform.dose_unit}>
						{#each units as u (u)}<option value={u}>{t(`radiology.dose_unit.${u}`)}</option>{/each}
					</Select>
				</Field>
			</div>
		{/if}
		<Field label="Catatan" id="perform-note">
			<Input id="perform-note" bind:value={perform.note} placeholder="Kontras, posisi, kendala" />
		</Field>
		<FormActions label="Tandai sudah dikerjakan" loading={busy} oncancel={close} />
	</form>
</Dialog>
