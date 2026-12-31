<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Scanned documents of a patient. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatDateTime, t } from '@rosela/i18n';
	import { Field, Select } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import ScannedFiles from '#lib/components/scanned-files.svelte';
	import { session } from '#lib/session.svelte.js';

	let { patientId, visitId }: { patientId: string; visitId?: string } = $props();
	const facility_id = session.facilityId!;
	const categories = [
		'identity',
		'guarantee',
		'referral',
		'consent',
		'result',
		'letter',
		'record',
		'photo',
		'other'
	] as const;
	let items = $state<Schemas['PatientFile'][]>([]);
	let category = $state<Schemas['FileCategory']>('identity');
	let failure = $state<string | null>(null);

	async function load() {
		const { data, error } = await api.GET(
			'/api/v1/facilities/{facility_id}/patients/{patient_id}/files',
			{ params: { path: { facility_id, patient_id: patientId } } }
		);
		failure = error ? errorText(error) : null;
		if (data) items = data.items;
	}
	$effect(() => {
		void patientId;
		void load();
	});

	async function add(title: string, content: string) {
		const { error } = await api.POST(
			'/api/v1/facilities/{facility_id}/patients/{patient_id}/files',
			{
				params: { path: { facility_id, patient_id: patientId } },
				body: { visit_id: visitId, category, title, content }
			}
		);
		if (error) return errorText(error);
		await load();
		return null;
	}

	async function remove(f: Schemas['PatientFile'], reason: string) {
		const { error } = await api.POST('/api/v1/facilities/{facility_id}/files/{file_id}/remove', {
			params: { path: { facility_id, file_id: f.id } },
			body: { reason }
		});
		if (error) return errorText(error);
		await load();
		return null;
	}
</script>

<ScannedFiles
	{items}
	{failure}
	{add}
	{remove}
	canManage={session.can('emr.file.manage')}
	detail={(f) =>
		`${t(`emr.file.category.${f.category}`)} · ${formatDateTime(f.uploaded_at)} · ${f.uploaded_by_name}`}
	fetch={(f) =>
		api.GET('/api/v1/facilities/{facility_id}/files/{file_id}', {
			params: { path: { facility_id, file_id: f.id } },
			parseAs: 'blob'
		})}
>
	{#snippet fields()}
		<Field label="Jenis" id="file-category">
			<Select id="file-category" bind:value={category}>
				{#each categories as c (c)}<option value={c}>{t(`emr.file.category.${c}`)}</option>{/each}
			</Select>
		</Field>
	{/snippet}
</ScannedFiles>
