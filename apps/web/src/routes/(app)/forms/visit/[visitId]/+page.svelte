<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The clinical forms of one visit, for those who screen patients without
     opening the whole examination. -->
<script lang="ts">
	import { Button } from '@rosela/ui';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import FormError from '#lib/components/form-error.svelte';
	import VisitForms from '#lib/components/visit-forms.svelte';
	import { formatDate, sexShort } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';
	import { visitFacts, type VisitFacts } from '#lib/visit-facts.js';

	const visitId = $derived(page.params.visitId!);
	let record = $state<VisitFacts | null>(null);
	let failure = $state<string | null>(null);

	$effect(() => {
		void visitFacts(visitId).then((r) => {
			record = r.facts;
			failure = r.failure;
		});
	});
</script>

<FormError message={failure} />
{#if record}
	<div class="flex flex-wrap items-end justify-between gap-3">
		<div class="grid gap-1">
			<h1 class="text-2xl font-extrabold">{record.patient.full_name}</h1>
			<p class="text-sm text-muted-foreground">
				No. RM {record.patient.mrn} · {sexShort(record.patient.sex)} · {record.visit.age_years} th ·
				{record.visit.unit_name}, {formatDate(record.visit.visit_date)}
			</p>
		</div>
		{#if session.can('emr.record.read')}
			<Button variant="outline" href={resolve('/(app)/exam/[visitId]', { visitId })}>
				Buka rekam medis
			</Button>
		{/if}
	</div>
	<VisitForms
		{visitId}
		editable={record.editable}
		patient={{
			sex: record.patient.sex,
			birthDate: record.patient.birth_date,
			visitDate: record.visit.visit_date
		}}
	/>
{:else if !failure}
	<p class="text-muted-foreground">Memuat…</p>
{/if}
