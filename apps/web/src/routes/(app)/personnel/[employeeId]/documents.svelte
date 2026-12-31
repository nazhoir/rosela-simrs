<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Scanned papers of an employee, and the required ones still missing. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatDateTime } from '@rosela/i18n';
	import { Alert, Field, Input, Select } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import ScannedFiles from '#lib/components/scanned-files.svelte';
	import { formatDate } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';

	let {
		employee_id,
		documents,
		changed
	}: {
		employee_id: string;
		documents: Schemas['EmployeeDocument'][];
		changed: () => Promise<void>;
	} = $props();
	const facility_id = session.facilityId!;
	let kinds = $state<Schemas['DocumentKind'][]>([]);
	let kind_id = $state('');
	let valid_until = $state('');
	let failure = $state<string | null>(null);

	const missing = $derived(
		kinds.filter((k) => k.is_active && k.is_required && !documents.some((d) => d.kind_id === k.id))
	);

	$effect(() => {
		api
			.GET('/api/v1/facilities/{facility_id}/hr/document-kinds', {
				params: { path: { facility_id } }
			})
			.then(({ data, error }) => {
				kinds = data?.items ?? [];
				failure = data ? null : errorText(error);
			});
	});

	async function add(title: string, content: string) {
		const { error } = await api.POST(
			'/api/v1/facilities/{facility_id}/hr/personnel/{employee_id}/documents',
			{
				params: { path: { facility_id, employee_id } },
				body: { kind_id: kind_id || null, title, valid_until: valid_until || null, content }
			}
		);
		if (error) return errorText(error);
		kind_id = '';
		valid_until = '';
		await changed();
		return null;
	}

	async function remove(d: Schemas['EmployeeDocument'], reason: string) {
		const { error } = await api.POST(
			'/api/v1/facilities/{facility_id}/hr/documents/{document_id}/remove',
			{ params: { path: { facility_id, document_id: d.id } }, body: { reason } }
		);
		if (error) return errorText(error);
		await changed();
		return null;
	}
</script>

{#if missing.length}
	<Alert>Berkas wajib yang belum ada: {missing.map((k) => k.name).join(', ')}.</Alert>
{/if}
<ScannedFiles
	heading="Berkas pegawai"
	items={documents}
	{failure}
	{add}
	{remove}
	canManage={session.can('hr.personnel.manage')}
	detail={(d) =>
		[
			d.kind_name,
			d.valid_until && `berlaku sampai ${formatDate(d.valid_until)}`,
			`${formatDateTime(d.uploaded_at)} oleh ${d.uploaded_by_name}`
		]
			.filter(Boolean)
			.join(' · ')}
	fetch={(d) =>
		api.GET('/api/v1/facilities/{facility_id}/hr/documents/{document_id}', {
			params: { path: { facility_id, document_id: d.id } },
			parseAs: 'blob'
		})}
>
	{#snippet fields()}
		<div class="grid gap-4 sm:grid-cols-2">
			<Field label="Jenis berkas" id="document-kind">
				<Select id="document-kind" bind:value={kind_id}>
					<option value="">Lainnya</option>
					{#each kinds.filter((k) => k.is_active) as k (k.id)}
						<option value={k.id}>{k.name}</option>
					{/each}
				</Select>
			</Field>
			<Field label="Berlaku sampai (opsional)" id="document-until">
				<Input id="document-until" type="date" bind:value={valid_until} />
			</Field>
		</div>
	{/snippet}
</ScannedFiles>
