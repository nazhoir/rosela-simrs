<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Fills one quality or safety form. The server scores every change. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
	import { Alert, Button, Card, Field, Input, Select } from '@rosela/ui';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { api } from '#lib/api.js';
	import { toAnswers, type Answers } from '#lib/clinical-forms.js';
	import ClinicalFormQuestions from '#lib/components/clinical-form-questions.svelte';
	import ClinicalFormResult from '#lib/components/clinical-form-result.svelte';
	import ClinicalFormSources from '#lib/components/clinical-form-sources.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import PatientSearch from '#lib/components/patient-search.svelte';
	import { today } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';

	const facility_id = session.facilityId!;
	const code = $derived(page.params.code!);
	let definition = $state<Schemas['FormDefinition'] | null>(null);
	let units = $state<Schemas['Unit'][]>([]);
	let projects = $state<Schemas['Project'][]>([]);
	let project = $state(page.url.searchParams.get('project') ?? '');
	const building = $derived(definition?.category === 'construction');
	let typed = $state<Answers>({});
	let check = $state<Schemas['FormCheck'] | null>(null);
	let asked = $state<ReadonlySet<string>>(new Set());
	let occurred_on = $state(today());
	let unit = $state('');
	let q = $state('');
	let found = $state<Schemas['PatientSummary'][]>([]);
	let patient = $state<Schemas['PatientSummary'] | null>(null);
	let showOpen = $state(false);
	let failure = $state<string | null>(null);
	let busy = $state(false);
	let timer: ReturnType<typeof setTimeout> | undefined;
	let latest = 0;

	const items = $derived(definition?.sections.flatMap((s) => s.items) ?? []);
	const answers = $derived(toAnswers(items, typed));
	const errors = $derived<Record<string, string>>({
		...(showOpen
			? Object.fromEntries((check?.missing ?? []).map((id) => [id, 'Belum dijawab.']))
			: {}),
		...Object.fromEntries((check?.invalid ?? []).map((e) => [e.item, t(e.code)]))
	});

	$effect(() => {
		api
			.GET('/api/v1/clinical-forms/{code}', { params: { path: { code } } })
			.then(({ data, error }) => {
				definition = data ?? null;
				typed = {};
				if (data) void evaluate();
				else failure = errorText(error);
			});
		if (session.can('core.unit.read'))
			api
				.GET('/api/v1/facilities/{facility_id}/units', { params: { path: { facility_id } } })
				.then(({ data }) => (units = data?.items ?? []));
		return () => clearTimeout(timer);
	});

	$effect(() => {
		if (building)
			api
				.GET('/api/v1/facilities/{facility_id}/quality/projects', {
					params: { path: { facility_id } }
				})
				.then(({ data }) => (projects = data?.items ?? []));
	});

	async function evaluate() {
		const call = ++latest;
		const { data, error } = await api.POST(
			'/api/v1/facilities/{facility_id}/quality/forms/{code}/evaluate',
			{ params: { path: { facility_id, code } }, body: { answers } }
		);
		// An answer changed meanwhile: a newer result is on its way.
		if (call !== latest) return;
		if (!data) {
			failure = errorText(error);
			return;
		}
		check = data;
		if (data.invalid.length === 0) asked = new Set(data.asked);
	}

	function changed() {
		clearTimeout(timer);
		timer = setTimeout(evaluate, 250);
	}

	async function save() {
		clearTimeout(timer);
		failure = null;
		busy = true;
		await evaluate();
		if (building && !project) {
			busy = false;
			failure = 'Pilih proyeknya.';
			return;
		}
		if (check?.invalid.length || check?.missing.length) {
			busy = false;
			showOpen = true;
			failure = 'Periksa pertanyaan yang ditandai.';
			return;
		}
		const { data, error } = await api.POST('/api/v1/facilities/{facility_id}/quality/records', {
			params: { path: { facility_id } },
			body: {
				form: code,
				occurred_on,
				unit_id: unit || undefined,
				patient_id: patient?.id,
				project_id: building ? project : undefined,
				answers
			}
		});
		busy = false;
		if (data) goto(resolve('/(app)/quality/[recordId]', { recordId: data.id }));
		else failure = errorText(error);
	}
</script>

{#if definition}
	<div>
		<h1 class="text-2xl font-extrabold">{definition.title}</h1>
		<p class="text-sm text-muted-foreground">{definition.description}</p>
	</div>
	{#if definition.category === 'incident'}
		<Alert>
			Laporan ini dibaca oleh tim mutu dan keselamatan untuk perbaikan, bukan untuk menyalahkan
			siapa pun. Jangan menulis nama pasien atau rekan kerja di dalam kronologi.
		</Alert>
	{/if}
	<div class="flex flex-wrap items-start gap-4">
		<div class="grid min-w-0 flex-[999_1_560px] gap-4">
			<Card title="Waktu dan tempat" contentClass="flex flex-wrap gap-4">
				<Field label="Tanggal" id="occurred">
					<Input id="occurred" type="date" max={today()} bind:value={occurred_on} />
				</Field>
				{#if building}
					<Field label="Proyek" id="project">
						<Select id="project" bind:value={project}>
							<option value="">Pilih proyek</option>
							{#each projects as p (p.id)}<option value={p.id}>{p.name}</option>{/each}
						</Select>
					</Field>
				{/if}
				{#if units.length}
					<Field label="Unit (opsional)" id="unit">
						<Select id="unit" bind:value={unit}>
							<option value="">Tanpa unit</option>
							{#each units.filter((u) => u.is_active) as u (u.id)}
								<option value={u.id}>{u.name}</option>
							{/each}
						</Select>
					</Field>
				{/if}
			</Card>
			{#if definition.category === 'incident' && session.can('patient.patient.read')}
				<Card title="Pasien (opsional)" contentClass="grid gap-2">
					{#if patient}
						<p class="flex flex-wrap items-center gap-3 text-sm">
							<span><strong>{patient.full_name}</strong> · {patient.mrn}</span>
							<Button size="sm" variant="outline" onclick={() => (patient = null)}>Ganti</Button>
						</p>
					{:else}
						<PatientSearch
							bind:q
							bind:results={found}
							onpick={(p) => {
								patient = p;
								found = [];
							}}
							onerror={(message) => (failure = message)}
						/>
					{/if}
				</Card>
			{/if}
			<ClinicalFormQuestions
				{definition}
				bind:typed
				{asked}
				calculated={check?.answers ?? {}}
				{errors}
				onchange={changed}
			/>
		</div>
		<aside class="sticky top-20 grid min-w-64 flex-[1_1_300px] gap-4">
			<Card title="Hasil" contentClass="grid gap-4">
				<ClinicalFormResult
					result={check?.result ?? null}
					open={check?.missing.length ?? 0}
					concludes={(definition.conclusions?.length ?? 0) > 0}
				/>
				<FormError message={failure} />
				<div class="flex flex-wrap gap-2">
					<Button loading={busy} onclick={save}>
						{definition.category === 'incident' ? 'Kirim laporan' : 'Simpan'}
					</Button>
					<Button variant="ghost" href={resolve('/(app)/quality')}>{t('action.cancel')}</Button>
				</div>
			</Card>
		</aside>
	</div>
	{#if definition.sources.length}<ClinicalFormSources {definition} />{/if}
{:else}
	<FormError message={failure} />
{/if}
