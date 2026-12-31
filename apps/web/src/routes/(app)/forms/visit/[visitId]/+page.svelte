<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The clinical forms of one visit, for those who screen patients without
     opening the whole examination. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText } from '@rosela/i18n';
	import { Button } from '@rosela/ui';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { api } from '#lib/api.js';
	import FormError from '#lib/components/form-error.svelte';
	import VisitForms from '#lib/components/visit-forms.svelte';
	import { formatDate, sexShort } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';

	const facility_id = session.facilityId!;
	const visitId = $derived(page.params.visitId!);
	let record = $state<Schemas['ClinicalRecord'] | null>(null);
	let failure = $state<string | null>(null);

	$effect(() => {
		api
			.GET('/api/v1/facilities/{facility_id}/visits/{visit_id}/record', {
				params: { path: { facility_id, visit_id: visitId } }
			})
			.then(({ data, error }) => {
				record = data ?? null;
				failure = data ? null : errorText(error);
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
		<Button variant="outline" href={resolve('/(app)/exam/[visitId]', { visitId })}>
			Buka rekam medis
		</Button>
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
