<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Fills a new clinical form for a visit. Vital signs taken at this visit
     are filled in at first. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText } from '@rosela/i18n';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { api } from '#lib/api.js';
	import { fromVitals } from '#lib/clinical-forms.js';
	import ClinicalFormEditor from '#lib/components/clinical-form-editor.svelte';
	import ClinicalFormSources from '#lib/components/clinical-form-sources.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import { formatDate, sexShort } from '#lib/format.js';
	import { visitFacts, type VisitFacts } from '#lib/visit-facts.js';

	const visitId = $derived(page.params.visitId!);
	const code = $derived(page.params.code!);
	let definition = $state<Schemas['FormDefinition'] | null>(null);
	let record = $state<VisitFacts | null>(null);
	let failure = $state<string | null>(null);

	$effect(() => {
		void Promise.all([
			api.GET('/api/v1/clinical-forms/{code}', { params: { path: { code } } }),
			visitFacts(visitId)
		]).then(([form, visit]) => {
			definition = form.data ?? null;
			record = visit.facts;
			failure = form.data ? visit.failure : errorText(form.error);
		});
	});

	const items = $derived((definition?.sections ?? []).flatMap((s) => s.items));
	const back = () => goto(resolve('/(app)/forms/visit/[visitId]', { visitId }));
</script>

<FormError message={failure} />
{#if definition && record}
	<div class="grid gap-1">
		<h1 class="text-2xl font-extrabold">{definition.title}</h1>
		<p class="text-sm text-muted-foreground">
			{record.patient.full_name} · No. RM {record.patient.mrn} · {sexShort(record.patient.sex)} ·
			{record.visit.age_years} th · {record.visit.unit_name}, {formatDate(record.visit.visit_date)}
		</p>
	</div>
	{#key `${visitId} ${code}`}
		<ClinicalFormEditor
			{visitId}
			{definition}
			initial={fromVitals(items, record.vitals)}
			onsaved={(saved) => goto(resolve('/(app)/forms/[formId]', { formId: saved.id }))}
			oncancel={back}
		/>
	{/key}
	<ClinicalFormSources {definition} />
{:else if !failure}
	<p class="text-muted-foreground">Memuat…</p>
{/if}
