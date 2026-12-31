<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Nutrition: the kitchen's meal list for a day and meal (diet in force,
     restrictions, trays served and intake), one patient's diet orders,
     malnutrition screening (MST) and the dietitian's care notes, and the
     list of diets. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
	import { Button, Card, Empty, Field, Input } from '@rosela/ui';
	import { onMount } from 'svelte';
	import { page } from '$app/state';
	import { api } from '#lib/api.js';
	import { poll } from '#lib/browser.js';
	import FormError from '#lib/components/form-error.svelte';
	import ViewSwitch from '#lib/components/view-switch.svelte';
	import { formatDate, today } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';
	import Diets from './diets.svelte';
	import MealTable from './meal-table.svelte';
	import MealTimes from './meal-times.svelte';
	import { meals } from './meals.js';
	import PatientRecord from './patient-record.svelte';
	import RecordDialogs from './record-dialogs.svelte';

	type Meal = Schemas['Meal'];
	type Entry = Schemas['MealListEntry'];

	const facility_id = session.facilityId!;
	const canManage = session.can('nutrition.diet.manage');
	const now = new Date().toLocaleTimeString('en-GB', {
		timeZone: session.facility?.facility.time_zone,
		hour: '2-digit',
		minute: '2-digit'
	});

	const MEAL_POLL_MS = 60_000;

	const views = [
		['meals', 'Daftar makan'],
		['diets', 'Jenis diet']
	] as const;
	let view = $state<'meals' | 'diets'>('meals');
	let day = $state(today());
	let meal = $state<Meal>(now < '10:00' ? 'breakfast' : now < '15:00' ? 'lunch' : 'dinner');
	let times = $state<Schemas['MealTime'][]>([]);
	const at = $derived(Object.fromEntries(times.map((x) => [x.meal, x.at])));
	let entries = $state<Entry[]>([]);
	let diets = $state<Schemas['Diet'][]>([]);
	let failure = $state<string | null>(null);
	let busy = $state(false);
	let recordDialogs = $state<ReturnType<typeof RecordDialogs>>();

	const counts = $derived({
		total: entries.length,
		served: entries.filter((e) => e.status === 'served').length,
		noDiet: entries.filter((e) => !e.diet_id).length
	});

	async function loadDiets() {
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/nutrition/diets', {
			params: { path: { facility_id } }
		});
		if (data) diets = data.items;
		else failure = errorText(error);
	}
	async function loadTimes() {
		const { data } = await api.GET('/api/v1/facilities/{facility_id}/nutrition/meal-times', {
			params: { path: { facility_id } }
		});
		if (data) times = data.items;
	}
	async function loadList() {
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/nutrition/meal-list', {
			params: { path: { facility_id }, query: { date: day, meal } }
		});
		if (data) entries = data.items;
		else failure = errorText(error);
	}
	onMount(async () => {
		await Promise.all([loadDiets(), loadTimes()]);
		const visit = page.url.searchParams.get('visit');
		if (visit) await openRecord(visit);
	});
	$effect(() => {
		void day;
		void meal;
		return poll(loadList, MEAL_POLL_MS);
	});

	async function serve(e: Entry, status: Schemas['MealStatus']) {
		busy = true;
		const res = await api.POST(
			'/api/v1/facilities/{facility_id}/visits/{visit_id}/nutrition/meals',
			{
				params: { path: { facility_id, visit_id: e.visit_id } },
				body: { day, meal, status }
			}
		);
		busy = false;
		if (res.error) failure = errorText(res.error);
		else {
			failure = null;
			if (record?.visit_id === e.visit_id) record = res.data;
			await loadList();
		}
	}

	async function setIntake(e: Entry, intake: string) {
		if (!intake) return;
		const res = await api.POST(
			'/api/v1/facilities/{facility_id}/visits/{visit_id}/nutrition/intake',
			{
				params: { path: { facility_id, visit_id: e.visit_id } },
				body: { day, meal, intake: intake as Schemas['Intake'] }
			}
		);
		if (res.error) failure = errorText(res.error);
		else {
			failure = null;
			await loadList();
		}
	}

	// ----- one patient --------------------------------------------------------------
	let record = $state<Schemas['NutritionRecord'] | null>(null);
	const patient = $derived(entries.find((e) => e.visit_id === record?.visit_id));

	async function openRecord(visit_id: string) {
		const { data, error } = await api.GET(
			'/api/v1/facilities/{facility_id}/visits/{visit_id}/nutrition',
			{ params: { path: { facility_id, visit_id } } }
		);
		if (data) {
			record = data;
		} else failure = errorText(error);
	}

	function startForm(which: 'order' | 'screening' | 'care') {
		failure = null;
		if (record) recordDialogs?.start(which, record);
	}
</script>

<div class="flex flex-wrap items-end justify-between gap-4 print:hidden">
	<div>
		<h1 class="text-2xl font-extrabold">{t('nav.nutrition')}</h1>
		<p class="text-sm text-muted-foreground">
			Daftar makan mengikuti diet yang berlaku untuk tiap jam makan pasien rawat inap.
		</p>
	</div>
	<ViewSwitch views={canManage ? views : views.slice(0, 1)} bind:value={view} />
</div>

<FormError message={failure} />

{#if view === 'meals'}
	<div class="flex flex-wrap items-end gap-3 print:hidden">
		<Field label="Tanggal" id="day"><Input id="day" type="date" bind:value={day} /></Field>
		<div class="flex flex-wrap gap-1.5" role="group" aria-label="Jam makan">
			{#each meals as m (m)}
				<Button size="sm" variant={meal === m ? 'default' : 'outline'} onclick={() => (meal = m)}>
					{t(`meal.${m}`)}{at[m] ? ` ${at[m]}` : ''}
				</Button>
			{/each}
		</div>
		<p class="text-sm text-muted-foreground">
			{counts.total} pasien · {counts.served} disajikan
			{counts.noDiet ? `· ${counts.noDiet} belum ada diet` : ''}
		</p>
		<Button variant="outline" onclick={() => window.print()}>Cetak daftar</Button>
	</div>

	<div class="flex flex-wrap items-start gap-4">
		<Card class="min-w-0 flex-[3_1_560px]">
			<h2 class="mb-2 hidden text-lg font-bold print:block">
				Daftar makan {t(`meal.${meal}`)}{at[meal] ? ` pukul ${at[meal]}` : ''}, {formatDate(day)}
			</h2>
			<MealTable {entries} {busy} onopen={openRecord} onserve={serve} onintake={setIntake} />
		</Card>

		<section class="grid min-w-0 flex-[2_1_380px] gap-4 print:hidden">
			{#if record}
				<PatientRecord
					{record}
					{patient}
					onorder={() => startForm('order')}
					onscreening={() => startForm('screening')}
					oncare={() => startForm('care')}
				/>
			{:else}
				<Empty.Root class="border bg-card">
					<Empty.Description>
						Pilih nama pasien untuk mengatur diet, skrining gizi dan asuhan gizi.
					</Empty.Description>
				</Empty.Root>
			{/if}
		</section>
	</div>
{:else}
	<Diets {diets} onchanged={loadDiets} />
	{#key times}<MealTimes {times} onsaved={(next) => (times = next)} />{/key}
{/if}

<RecordDialogs
	bind:this={recordDialogs}
	{meal}
	{diets}
	patientName={patient?.patient_name}
	onsaved={(saved) => {
		record = saved;
		void loadList();
	}}
/>
