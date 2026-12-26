<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Nutrition: the kitchen's meal list for a day and meal (diet in force,
     restrictions, trays served and intake), one patient's diet orders,
     malnutrition screening (MST) and the dietitian's care notes, and the
     list of diets. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatDateTime, t } from '@rosela/i18n';
	import { Badge, Button, Card, Dialog, Field, Input, Select, Textarea } from '@rosela/ui';
	import { onMount } from 'svelte';
	import { page } from '$app/state';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import { formatDate, readNumber, sexShort } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';

	type Meal = Schemas['Meal'];
	type Entry = Schemas['MealListEntry'];

	const facility_id = session.facilityId!;
	const can = {
		order: session.can('nutrition.order.write'),
		serve: session.can('nutrition.meal.serve'),
		screen: session.can('nutrition.screening.record'),
		care: session.can('nutrition.care.write'),
		manage: session.can('nutrition.diet.manage')
	};
	const meals: Meal[] = ['breakfast', 'lunch', 'dinner'];
	const intakes: Schemas['Intake'][] = ['none', 'quarter', 'half', 'three_quarters', 'all'];
	const weightLoss: Schemas['WeightLoss'][] = [
		'no',
		'unsure',
		'kg_1_5',
		'kg_6_10',
		'kg_11_15',
		'kg_over_15',
		'amount_unsure'
	];
	const kinds: Schemas['DietKind'][] = ['regular', 'soft', 'liquid', 'therapeutic', 'nil_by_mouth'];
	const today = () => new Date().toLocaleDateString('sv-SE', { timeZone: 'Asia/Jakarta' });
	const hour = Number(
		new Date().toLocaleTimeString('en-GB', { timeZone: 'Asia/Jakarta', hour: '2-digit' })
	);

	let view = $state<'meals' | 'diets'>('meals');
	let day = $state(today());
	let meal = $state<Meal>(hour < 10 ? 'breakfast' : hour < 15 ? 'lunch' : 'dinner');
	let entries = $state<Entry[]>([]);
	let diets = $state<Schemas['Diet'][]>([]);
	let failure = $state<string | null>(null);
	let busy = $state(false);
	let dialog = $state<'order' | 'screening' | 'care' | 'diet' | null>(null);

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
	async function loadList() {
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/nutrition/meal-list', {
			params: { path: { facility_id }, query: { date: day, meal } }
		});
		if (data) entries = data.items;
		else failure = errorText(error);
	}
	onMount(async () => {
		await loadDiets();
		const visit = page.url.searchParams.get('visit');
		if (visit) await openRecord(visit);
	});
	$effect(() => {
		void day;
		void meal;
		loadList();
		const timer = setInterval(loadList, 60_000);
		return () => clearInterval(timer);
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
	const patient = $derived(entries.find((e) => e.visit_id === record?.visit_id));

	async function openRecord(visit_id: string) {
		const { data, error } = await api.GET(
			'/api/v1/facilities/{facility_id}/visits/{visit_id}/nutrition',
			{ params: { path: { facility_id, visit_id } } }
		);
		if (data) {
			record = data;
			resetForms(data);
		} else failure = errorText(error);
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

	function openDialog(which: 'order' | 'screening' | 'care') {
		failure = null;
		if (record) resetForms(record);
		dialog = which;
	}

	async function after(res: { data?: Schemas['NutritionRecord']; error?: unknown }) {
		busy = false;
		if (res.data) {
			failure = null;
			dialog = null;
			record = res.data;
			await loadList();
		} else failure = errorText(res.error);
	}

	const blank = (v: string) => (v.trim() === '' ? undefined : v.trim());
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
					restrictions: blank(order.restrictions),
					note: blank(order.note)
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
				body: { ...screening, note: blank(screening.note) }
			})
		);
	}

	async function saveCare(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		await after(
			await api.POST('/api/v1/facilities/{facility_id}/visits/{visit_id}/nutrition/care-notes', {
				params: { path: visitPath() },
				body: { ...care, monitoring: blank(care.monitoring) }
			})
		);
	}

	// ----- diets --------------------------------------------------------------------
	const emptyDiet = {
		code: '',
		name: '',
		kind: 'regular' as Schemas['DietKind'],
		energy_kcal: '',
		description: ''
	};
	let diet = $state({ ...emptyDiet });
	let dietEdit = $state<string | null>(null);
	function startDiet(x?: Schemas['Diet']) {
		failure = null;
		dietEdit = x?.id ?? null;
		diet = x
			? {
					code: x.code,
					name: x.name,
					kind: x.kind,
					energy_kcal: x.energy_kcal == null ? '' : String(x.energy_kcal),
					description: x.description ?? ''
				}
			: { ...emptyDiet };
		dialog = 'diet';
	}
	async function saveDiet(e: SubmitEvent) {
		e.preventDefault();
		const energy = readNumber(diet.energy_kcal);
		if (Number.isNaN(energy)) {
			failure = 'Isi energi dengan angka.';
			return;
		}
		const existing = diets.find((x) => x.id === dietEdit);
		const body = {
			code: diet.code,
			name: diet.name,
			kind: diet.kind,
			energy_kcal: energy,
			description: blank(diet.description),
			is_active: existing?.is_active ?? true
		};
		const { error } = dietEdit
			? await api.PUT('/api/v1/facilities/{facility_id}/nutrition/diets/{diet_id}', {
					params: { path: { facility_id, diet_id: dietEdit } },
					body
				})
			: await api.POST('/api/v1/facilities/{facility_id}/nutrition/diets', {
					params: { path: { facility_id } },
					body
				});
		if (error) failure = errorText(error);
		else {
			failure = null;
			dialog = null;
			await loadDiets();
		}
	}
	async function toggleDiet(x: Schemas['Diet']) {
		const { error } = await api.PUT('/api/v1/facilities/{facility_id}/nutrition/diets/{diet_id}', {
			params: { path: { facility_id, diet_id: x.id } },
			body: {
				code: x.code,
				name: x.name,
				kind: x.kind,
				energy_kcal: x.energy_kcal ?? undefined,
				description: x.description ?? undefined,
				is_active: !x.is_active
			}
		});
		if (error) failure = errorText(error);
		else await loadDiets();
	}
</script>

<div class="flex flex-wrap items-end justify-between gap-4 print:hidden">
	<div>
		<h1 class="text-2xl font-extrabold">{t('nav.nutrition')}</h1>
		<p class="text-sm text-muted-foreground">
			Daftar makan mengikuti diet yang berlaku untuk tiap jam makan pasien rawat inap.
		</p>
	</div>
	<div class="flex flex-wrap gap-1.5">
		<Button
			size="sm"
			variant={view === 'meals' ? 'default' : 'outline'}
			onclick={() => (view = 'meals')}
		>
			Daftar makan
		</Button>
		{#if can.manage}
			<Button
				size="sm"
				variant={view === 'diets' ? 'default' : 'outline'}
				onclick={() => (view = 'diets')}
			>
				Jenis diet
			</Button>
		{/if}
	</div>
</div>

<FormError message={dialog ? null : failure} />

{#if view === 'meals'}
	<div class="flex flex-wrap items-end gap-3 print:hidden">
		<Field label="Tanggal" id="day"><Input id="day" type="date" bind:value={day} /></Field>
		<div class="flex flex-wrap gap-1.5" role="group" aria-label="Jam makan">
			{#each meals as m (m)}
				<Button size="sm" variant={meal === m ? 'default' : 'outline'} onclick={() => (meal = m)}>
					{t(`meal.${m}`)}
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
				Daftar makan {t(`meal.${meal}`)}, {formatDate(day)}
			</h2>
			<table class="w-full text-sm">
				<thead class="text-left text-xs text-muted-foreground">
					<tr>
						<th class="px-2 py-1">Pasien</th>
						<th class="px-2 py-1">Tempat</th>
						<th class="px-2 py-1">Diet</th>
						<th class="px-2 py-1 print:hidden">Penyajian</th>
					</tr>
				</thead>
				<tbody>
					{#each entries as e (e.visit_id)}
						<tr class="border-t align-top">
							<td class="px-2 py-2">
								<button
									class="text-left font-semibold hover:underline"
									onclick={() => openRecord(e.visit_id)}
								>
									{e.patient_name}
								</button>
								<p class="text-xs text-muted-foreground">
									{e.mrn} · {sexShort(e.sex)} · {e.age_years} tahun
								</p>
								{#if e.at_risk}<Badge tone="danger">Risiko malnutrisi</Badge>{/if}
							</td>
							<td class="px-2 py-2">
								{e.ward_name}<br />
								<span class="text-xs text-muted-foreground">
									{e.room_name ?? '-'}
									{e.bed_code ?? ''}
								</span>
							</td>
							<td class="px-2 py-2">
								{#if e.diet_name}
									<span class="font-medium">{e.diet_name}</span>
									{#if e.restrictions}<p class="text-xs text-destructive">{e.restrictions}</p>{/if}
									{#if e.diet_note}<p class="text-xs text-muted-foreground">{e.diet_note}</p>{/if}
								{:else}
									<span class="text-muted-foreground">Belum ada diet</span>
								{/if}
							</td>
							<td class="px-2 py-2 print:hidden">
								{#if e.status}
									<Badge tone={e.status === 'served' ? 'success' : 'neutral'}>
										{t(`meal.status.${e.status}`)}
									</Badge>
								{/if}
								{#if can.serve && e.diet_id}
									<div class="mt-1 flex flex-wrap gap-1">
										{#if e.diet_kind !== 'nil_by_mouth'}
											<Button
												size="sm"
												variant="outline"
												disabled={busy}
												onclick={() => serve(e, 'served')}
											>
												Disajikan
											</Button>
											<Button
												size="sm"
												variant="ghost"
												disabled={busy}
												onclick={() => serve(e, 'refused')}
											>
												Ditolak
											</Button>
										{/if}
										<Button
											size="sm"
											variant="ghost"
											disabled={busy}
											onclick={() => serve(e, 'not_served')}
										>
											Tidak disajikan
										</Button>
									</div>
									{#if e.status === 'served'}
										<Select
											class="mt-1"
											aria-label="Sisa makanan"
											value={e.intake ?? ''}
											onchange={(ev: Event) => setIntake(e, (ev.target as HTMLSelectElement).value)}
										>
											<option value="">Habis berapa?</option>
											{#each intakes as i (i)}<option value={i}>
													{t(`meal.intake.${i}`)}
												</option>{/each}
										</Select>
									{/if}
								{/if}
							</td>
						</tr>
					{:else}
						<tr>
							<td colspan="4" class="px-2 py-6 text-center text-muted-foreground">
								Tidak ada pasien rawat inap pada tanggal ini.
							</td>
						</tr>
					{/each}
				</tbody>
			</table>
		</Card>

		<section class="grid min-w-0 flex-[2_1_380px] gap-4 print:hidden">
			{#if record}
				<Card
					title={patient?.patient_name ?? 'Pasien'}
					description={patient
						? `${patient.ward_name} · ${patient.room_name ?? ''} ${patient.bed_code ?? ''}`
						: undefined}
				>
					<h3 class="text-sm font-semibold">Riwayat diet</h3>
					<ul class="mt-1 grid gap-1 text-sm">
						{#each record.orders as o (o.id)}
							<li>
								<strong>{o.diet_name}</strong> mulai {formatDate(o.starts_on)}
								{t(`meal.${o.starts_meal}`).toLowerCase()}
								{o.restrictions ? `· ${o.restrictions}` : ''}
								<span class="block text-xs text-muted-foreground">
									{o.ordered_by_name}, {formatDateTime(o.ordered_at)}
								</span>
							</li>
						{:else}
							<li class="text-muted-foreground">Belum ada diet.</li>
						{/each}
					</ul>
					{#if can.order}
						<Button class="mt-3" size="sm" variant="outline" onclick={() => openDialog('order')}>
							Atur diet
						</Button>
					{/if}
				</Card>

				<Card title="Skrining gizi (MST)">
					<ul class="grid gap-1 text-sm">
						{#each record.screenings as s (s.id)}
							<li>
								Skor {s.score}
								{#if s.at_risk}<Badge tone="danger">Berisiko</Badge>{:else}<Badge tone="success">
										Tidak berisiko
									</Badge>{/if}
								<span class="block text-xs text-muted-foreground">
									{t(`mst.weight_loss.${s.weight_loss}`)}{s.poor_appetite
										? ', nafsu makan berkurang'
										: ''}
									· {s.recorded_by_name}, {formatDateTime(s.recorded_at)}
								</span>
							</li>
						{:else}
							<li class="text-muted-foreground">Belum diskrining.</li>
						{/each}
					</ul>
					{#if can.screen}
						<Button
							class="mt-3"
							size="sm"
							variant="outline"
							onclick={() => openDialog('screening')}
						>
							Isi skrining
						</Button>
					{/if}
				</Card>

				<Card title="Asuhan gizi">
					<ul class="grid gap-3 text-sm">
						{#each record.care_notes as n (n.id)}
							<li>
								<p><strong>Asesmen:</strong> {n.assessment}</p>
								<p><strong>Diagnosis gizi:</strong> {n.diagnosis}</p>
								<p><strong>Intervensi:</strong> {n.intervention}</p>
								{#if n.monitoring}<p><strong>Monitoring:</strong> {n.monitoring}</p>{/if}
								<p class="text-xs text-muted-foreground">
									{n.author_name}, {formatDateTime(n.written_at)}
								</p>
							</li>
						{:else}
							<li class="text-muted-foreground">Belum ada catatan asuhan gizi.</li>
						{/each}
					</ul>
					{#if can.care}
						<Button class="mt-3" size="sm" variant="outline" onclick={() => openDialog('care')}>
							Tulis catatan
						</Button>
					{/if}
				</Card>
			{:else}
				<p class="rounded-xl border bg-card p-6 text-muted-foreground">
					Pilih nama pasien untuk mengatur diet, skrining gizi dan asuhan gizi.
				</p>
			{/if}
		</section>
	</div>
{:else}
	<div><Button onclick={() => startDiet()}>Tambah jenis diet</Button></div>
	<Card>
		<ul class="grid gap-2">
			{#each diets as x (x.id)}
				<li class="flex flex-wrap items-center justify-between gap-2 text-sm">
					<span>
						<span class="font-mono text-xs">{x.code}</span> · {x.name} · {t(`diet.kind.${x.kind}`)}
						{x.energy_kcal ? `· ${x.energy_kcal} kkal` : ''}
					</span>
					<span class="flex items-center gap-2">
						<Badge tone={x.is_active ? 'success' : 'neutral'}>
							{x.is_active ? 'Aktif' : 'Nonaktif'}
						</Badge>
						<Button size="sm" variant="ghost" onclick={() => startDiet(x)}>Ubah</Button>
						<Button size="sm" variant="ghost" onclick={() => toggleDiet(x)}>
							{x.is_active ? 'Nonaktifkan' : 'Aktifkan'}
						</Button>
					</span>
				</li>
			{:else}
				<li class="text-sm text-muted-foreground">Belum ada jenis diet.</li>
			{/each}
		</ul>
	</Card>
{/if}

<Dialog
	open={dialog === 'order'}
	title="Atur diet"
	description={patient?.patient_name}
	error={failure}
	onclose={() => {
		dialog = null;
		failure = null;
	}}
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
		<FormActions label="Simpan diet" loading={busy} oncancel={() => (dialog = null)} />
	</form>
</Dialog>

<Dialog
	open={dialog === 'screening'}
	title="Skrining gizi (MST)"
	description={patient?.patient_name}
	error={failure}
	onclose={() => {
		dialog = null;
		failure = null;
	}}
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
		<FormActions label="Simpan skrining" loading={busy} oncancel={() => (dialog = null)} />
	</form>
</Dialog>

<Dialog
	open={dialog === 'care'}
	title="Asuhan gizi"
	description={patient?.patient_name}
	error={failure}
	onclose={() => {
		dialog = null;
		failure = null;
	}}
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
		<FormActions label="Simpan catatan" loading={busy} oncancel={() => (dialog = null)} />
	</form>
</Dialog>

<Dialog
	open={dialog === 'diet'}
	title={dietEdit ? 'Ubah diet' : 'Tambah diet'}
	error={failure}
	onclose={() => {
		dialog = null;
		failure = null;
	}}
>
	<form class="grid gap-4" onsubmit={saveDiet} novalidate>
		<div class="grid gap-4 sm:grid-cols-2">
			<Field label="Kode" id="d-code">
				<Input id="d-code" bind:value={diet.code} disabled={!!dietEdit} />
			</Field>
			<Field label="Nama" id="d-name"><Input id="d-name" bind:value={diet.name} /></Field>
			<Field label="Jenis" id="d-kind">
				<Select id="d-kind" bind:value={diet.kind}>
					{#each kinds as k (k)}<option value={k}>{t(`diet.kind.${k}`)}</option>{/each}
				</Select>
			</Field>
			<Field label="Energi (kkal, opsional)" id="d-kcal">
				<Input id="d-kcal" type="number" min="0" bind:value={diet.energy_kcal} />
			</Field>
			<div class="sm:col-span-2">
				<Field label="Keterangan" id="d-desc">
					<Input id="d-desc" bind:value={diet.description} />
				</Field>
			</div>
		</div>
		<FormActions
			label={dietEdit ? t('action.save') : t('action.add')}
			oncancel={() => (dialog = null)}
		/>
	</form>
</Dialog>
