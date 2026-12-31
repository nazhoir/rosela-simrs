<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Records a birth in a visit of the mother. A child born alive gets a
     patient record at once. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
	import { Checkbox, Dialog, Field, Input, Label, Select, Textarea } from '@rosela/ui';
	import { onMount } from 'svelte';
	import { api } from '#lib/api.js';
	import { localInput } from '#lib/clinical-forms.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import { given } from '#lib/forms.js';
	import { readNumber } from '#lib/format.js';
	import { activeEmployees } from '#lib/reference.js';
	import { session } from '#lib/session.svelte.js';

	let {
		visitId,
		next,
		onclose,
		onsaved
	}: {
		visitId: string;
		/** Which child of this birth: 1, or more for twins. */
		next: number;
		onclose: () => void;
		onsaved: (b: Schemas['Birth']) => void;
	} = $props();

	const facility_id = session.facilityId!;
	const deliveries = ['spontaneous', 'assisted_breech', 'vacuum', 'forceps', 'caesarean'] as const;
	const attendants = ['doctor', 'specialist', 'midwife', 'nurse'];
	const numbers = [
		['gestation_weeks', 'Usia kehamilan (minggu)'],
		['child_number', 'Anak ke'],
		['weight_g', 'Berat (gram)'],
		['length_cm', 'Panjang (cm)'],
		['head_cm', 'Lingkar kepala (cm)'],
		['apgar_1', 'APGAR menit 1'],
		['apgar_5', 'APGAR menit 5'],
		['apgar_10', 'APGAR menit 10']
	] as const;
	let people = $state<Schemas['Employee'][]>([]);
	// svelte-ignore state_referenced_locally
	let form = $state({
		outcome: 'live' as Schemas['BirthOutcome'],
		born_at: localInput(new Date()),
		sex: 'female' as Schemas['Sex'],
		delivery: 'spontaneous' as Schemas['Delivery'],
		several: next > 1,
		gestation_weeks: '',
		child_number: '',
		weight_g: '',
		length_cm: '',
		head_cm: '',
		apgar_1: '',
		apgar_5: '',
		apgar_10: '',
		father_name: '',
		attendant_id: '',
		complication: '',
		note: ''
	});
	let failure = $state<string | null>(null);
	let busy = $state(false);

	onMount(async () => {
		people = (await activeEmployees(facility_id)).filter((e) =>
			attendants.includes(e.practitioner_kind ?? '')
		);
	});

	async function save(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const number = (key: (typeof numbers)[number][0]) => readNumber(form[key]);
		const decimal = (key: 'length_cm' | 'head_cm') => {
			const v = readNumber(form[key]);
			return v === undefined ? undefined : String(v);
		};
		const { data, error } = await api.POST(
			'/api/v1/facilities/{facility_id}/visits/{visit_id}/births',
			{
				params: { path: { facility_id, visit_id: visitId } },
				body: {
					outcome: form.outcome,
					born_at: new Date(form.born_at).toISOString(),
					sex: form.sex,
					delivery: form.delivery,
					birth_order: next,
					several: form.several,
					gestation_weeks: number('gestation_weeks'),
					child_number: number('child_number'),
					weight_g: number('weight_g'),
					length_cm: decimal('length_cm'),
					head_cm: decimal('head_cm'),
					apgar_1: number('apgar_1'),
					apgar_5: number('apgar_5'),
					apgar_10: number('apgar_10'),
					father_name: given(form.father_name),
					attendant_id: form.attendant_id || undefined,
					complication: given(form.complication),
					note: given(form.note)
				}
			}
		);
		busy = false;
		if (data) onsaved(data);
		else failure = errorText(error);
	}
</script>

<Dialog
	open
	title={next > 1 ? `Catat kelahiran, bayi ke-${next}` : 'Catat kelahiran'}
	description="Bayi yang lahir hidup langsung mendapat nomor rekam medis atas nama ibunya."
	size="xl"
	error={failure}
	{onclose}
>
	<form class="grid gap-4" onsubmit={save}>
		<div class="grid gap-3 sm:grid-cols-3">
			<Field label="Keadaan" id="birth-outcome">
				<Select id="birth-outcome" bind:value={form.outcome}>
					<option value="live">{t('birth.outcome.live')}</option>
					<option value="stillborn">{t('birth.outcome.stillborn')}</option>
				</Select>
			</Field>
			<Field label="Waktu lahir" id="born_at">
				<Input id="born_at" type="datetime-local" bind:value={form.born_at} />
			</Field>
			<Field label="Jenis kelamin" id="birth-sex">
				<Select id="birth-sex" bind:value={form.sex}>
					<option value="female">{t('sex.female')}</option>
					<option value="male">{t('sex.male')}</option>
					<option value="unknown">{t('sex.unknown')}</option>
				</Select>
			</Field>
			<Field label="Cara lahir" id="delivery">
				<Select id="delivery" bind:value={form.delivery}>
					{#each deliveries as d (d)}<option value={d}>{t(`birth.delivery.${d}`)}</option>{/each}
				</Select>
			</Field>
			<Field label="Penolong" id="attendant">
				<Select id="attendant" bind:value={form.attendant_id}>
					<option value="">Tidak dicatat</option>
					{#each people as p (p.id)}<option value={p.id}>{p.full_name}</option>{/each}
				</Select>
			</Field>
			<Field label="Nama ayah (opsional)" id="father_name">
				<Input id="father_name" maxlength={200} bind:value={form.father_name} />
			</Field>
			{#each numbers as [key, label] (key)}
				<Field {label} id="birth-{key}">
					<Input id="birth-{key}" inputmode="decimal" bind:value={form[key]} />
				</Field>
			{/each}
		</div>
		{#if next === 1}
			<Label class="font-normal">
				<Checkbox bind:checked={form.several} /> Kelahiran kembar
			</Label>
		{/if}
		<Field label="Penyulit (opsional)" id="complication">
			<Input id="complication" maxlength={500} bind:value={form.complication} />
		</Field>
		<Field label="Catatan (opsional)" id="birth-note">
			<Textarea id="birth-note" rows={2} maxlength={1000} bind:value={form.note} />
		</Field>
		<FormActions loading={busy} disabled={!form.born_at} oncancel={onclose} />
	</form>
</Dialog>
