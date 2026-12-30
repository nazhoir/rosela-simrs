<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The forms of a patient's nutrition record: a diet order, a malnutrition
     screening (MST) and a dietitian's care note. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
	import { Dialog, Field, Input, Select, Textarea } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import { today } from '#lib/format.js';
	import { given } from '#lib/forms.js';
	import { session } from '#lib/session.svelte.js';
	import { meals } from './meals.js';

	type Meal = Schemas['Meal'];
	type NutritionRecord = Schemas['NutritionRecord'];
	let {
		meal,
		diets,
		patientName,
		onsaved
	}: {
		/** The meal on screen, from which a new diet starts. */
		meal: Meal;
		diets: Schemas['Diet'][];
		patientName: string | undefined;
		onsaved: (record: NutritionRecord) => void;
	} = $props();

	const weightLoss: Schemas['WeightLoss'][] = [
		'no',
		'unsure',
		'kg_1_5',
		'kg_6_10',
		'kg_11_15',
		'kg_over_15',
		'amount_unsure'
	];

	const facility_id = session.facilityId!;
	let dialog = $state<'order' | 'screening' | 'care' | null>(null);
	let failure = $state<string | null>(null);
	let busy = $state(false);
	let record = $state<NutritionRecord | null>(null);
	let order = $state({
		diet_id: '',
		starts_on: today(),
		starts_meal: 'lunch' as Meal,
		restrictions: '',
		note: ''
	});
	let screening = $state({
		weight_loss: 'no' as Schemas['WeightLoss'],
		poor_appetite: false,
		note: ''
	});
	let care = $state({ assessment: '', diagnosis: '', intervention: '', monitoring: '' });

	export function start(which: NonNullable<typeof dialog>, of: NutritionRecord) {
		record = of;
		resetForms(of);
		failure = null;
		dialog = which;
	}

	function close() {
		dialog = null;
		failure = null;
	}

	function resetForms(data: Schemas['NutritionRecord']) {
		order = {
			diet_id: data.orders[0]?.diet_id ?? '',
			starts_on: today(),
			starts_meal: meal,
			restrictions: data.orders[0]?.restrictions ?? '',
			note: ''
		};
		screening = { weight_loss: 'no', poor_appetite: false, note: '' };
		care = { assessment: '', diagnosis: '', intervention: '', monitoring: '' };
	}

	async function after(res: { data?: Schemas['NutritionRecord']; error?: unknown }) {
		busy = false;
		if (res.data) {
			close();
			onsaved(res.data);
		} else failure = errorText(res.error);
	}

	const visitPath = () => ({ facility_id, visit_id: record!.visit_id });

	async function saveOrder(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		await after(
			await api.POST('/api/v1/facilities/{facility_id}/visits/{visit_id}/nutrition/diet-orders', {
				params: { path: visitPath() },
				body: {
					diet_id: order.diet_id,
					starts_on: order.starts_on,
					starts_meal: order.starts_meal,
					restrictions: given(order.restrictions),
					note: given(order.note)
				}
			})
		);
	}

	async function saveScreening(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		await after(
			await api.POST('/api/v1/facilities/{facility_id}/visits/{visit_id}/nutrition/screenings', {
				params: { path: visitPath() },
				body: { ...screening, note: given(screening.note) }
			})
		);
	}

	async function saveCare(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		await after(
			await api.POST('/api/v1/facilities/{facility_id}/visits/{visit_id}/nutrition/care-notes', {
				params: { path: visitPath() },
				body: { ...care, monitoring: given(care.monitoring) }
			})
		);
	}
</script>

<Dialog
	open={dialog === 'order'}
	title="Atur diet"
	description={patientName}
	error={failure}
	onclose={close}
>
	<form class="grid gap-4" onsubmit={saveOrder} novalidate>
		<div class="grid gap-4 sm:grid-cols-2">
			<div class="sm:col-span-2">
				<Field label="Diet" id="o-diet">
					<Select id="o-diet" bind:value={order.diet_id}>
						<option value="">Pilih diet</option>
						{#each diets.filter((d) => d.is_active) as d (d.id)}
							<option value={d.id}>{d.name}</option>
						{/each}
					</Select>
				</Field>
			</div>
			<Field label="Mulai tanggal" id="o-day">
				<Input id="o-day" type="date" bind:value={order.starts_on} />
			</Field>
			<Field label="Mulai jam makan" id="o-meal">
				<Select id="o-meal" bind:value={order.starts_meal}>
					{#each meals as m (m)}<option value={m}>{t(`meal.${m}`)}</option>{/each}
				</Select>
			</Field>
			<div class="sm:col-span-2">
				<Field label="Pantangan dan alergi" id="o-restr">
					<Input id="o-restr" bind:value={order.restrictions} />
				</Field>
			</div>
			<div class="sm:col-span-2">
				<Field label="Catatan untuk dapur" id="o-note">
					<Input id="o-note" bind:value={order.note} />
				</Field>
			</div>
		</div>
		<FormActions label="Simpan diet" loading={busy} oncancel={close} />
	</form>
</Dialog>

<Dialog
	open={dialog === 'screening'}
	title="Skrining gizi (MST)"
	description={patientName}
	error={failure}
	onclose={close}
>
	<form class="grid gap-4" onsubmit={saveScreening} novalidate>
		<Field label="Berat badan turun tanpa sengaja akhir-akhir ini?" id="s-wl">
			<Select id="s-wl" bind:value={screening.weight_loss}>
				{#each weightLoss as w (w)}<option value={w}>
						{t(`mst.weight_loss.${w}`)}
					</option>{/each}
			</Select>
		</Field>
		<label class="flex items-center gap-2 text-sm">
			<input type="checkbox" bind:checked={screening.poor_appetite} />
			Makan sedikit karena nafsu makan berkurang
		</label>
		<Field label="Catatan" id="s-note">
			<Input id="s-note" bind:value={screening.note} />
		</Field>
		<FormActions label="Simpan skrining" loading={busy} oncancel={close} />
	</form>
</Dialog>

<Dialog
	open={dialog === 'care'}
	title="Asuhan gizi"
	description={patientName}
	error={failure}
	onclose={close}
>
	<form class="grid gap-4" onsubmit={saveCare} novalidate>
		<Field label="Asesmen" id="c-a">
			<Textarea id="c-a" bind:value={care.assessment} rows={2} />
		</Field>
		<Field label="Diagnosis gizi" id="c-d">
			<Input id="c-d" bind:value={care.diagnosis} />
		</Field>
		<Field label="Intervensi" id="c-i">
			<Textarea id="c-i" bind:value={care.intervention} rows={2} />
		</Field>
		<Field label="Monitoring dan evaluasi" id="c-m">
			<Input id="c-m" bind:value={care.monitoring} />
		</Field>
		<FormActions label="Simpan catatan" loading={busy} oncancel={close} />
	</form>
</Dialog>
