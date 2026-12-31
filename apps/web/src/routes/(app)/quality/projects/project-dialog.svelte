<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Adds or changes a building project. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
	import { Dialog, Field, Input, Select, Textarea } from '@rosela/ui';
	import { untrack } from 'svelte';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import { today } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';

	let {
		project,
		onclose,
		saved
	}: {
		/** None for a new one. */
		project: Schemas['Project'] | null;
		onclose: () => void;
		saved: () => Promise<void>;
	} = $props();

	const facility_id = session.facilityId!;
	let units = $state<Schemas['Unit'][]>([]);
	let form = $state(
		untrack(() => ({
			name: project?.name ?? '',
			location: project?.location ?? '',
			unit_id: project?.unit_id ?? '',
			contractor: project?.contractor ?? '',
			starts_on: project?.starts_on ?? today(),
			ends_on: project?.ends_on ?? '',
			status: project?.status ?? ('planned' as Schemas['ProjectStatus']),
			icra_every_days: String(project?.icra_every_days ?? (project ? '' : 1)),
			pcra_every_days: String(project?.pcra_every_days ?? (project ? '' : 7)),
			note: project?.note ?? ''
		}))
	);
	let failure = $state<string | null>(null);
	let busy = $state(false);

	$effect(() => {
		if (session.can('core.unit.read'))
			api
				.GET('/api/v1/facilities/{facility_id}/units', { params: { path: { facility_id } } })
				.then(({ data }) => (units = data?.items ?? []));
	});

	async function save(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const body = {
			...form,
			unit_id: form.unit_id || null,
			contractor: form.contractor || null,
			ends_on: form.ends_on || null,
			icra_every_days: Number(form.icra_every_days) || null,
			pcra_every_days: Number(form.pcra_every_days) || null,
			note: form.note || null
		};
		const { data, error } = project
			? await api.PUT('/api/v1/facilities/{facility_id}/quality/projects/{project_id}', {
					params: { path: { facility_id, project_id: project.id } },
					body
				})
			: await api.POST('/api/v1/facilities/{facility_id}/quality/projects', {
					params: { path: { facility_id } },
					body
				});
		busy = false;
		failure = data ? null : errorText(error);
		if (!data) return;
		onclose();
		await saved();
	}
</script>

<Dialog open title={project ? 'Ubah proyek' : 'Tambah proyek'} error={failure} {onclose}>
	<form class="grid gap-4" onsubmit={save}>
		<div class="grid gap-4 sm:grid-cols-2">
			<Field label="Nama proyek" id="project-name">
				<Input id="project-name" maxlength={200} bind:value={form.name} required />
			</Field>
			<Field label="Lokasi" id="project-location">
				<Input id="project-location" maxlength={200} bind:value={form.location} required />
			</Field>
			<Field label="Unit (opsional)" id="project-unit">
				<Select id="project-unit" bind:value={form.unit_id}>
					<option value="">Tanpa unit</option>
					{#each units as u (u.id)}<option value={u.id}>{u.name}</option>{/each}
				</Select>
			</Field>
			<Field label="Kontraktor (opsional)" id="project-contractor">
				<Input id="project-contractor" maxlength={200} bind:value={form.contractor} />
			</Field>
			<Field label="Mulai" id="project-start">
				<Input id="project-start" type="date" bind:value={form.starts_on} required />
			</Field>
			<Field label="Rencana selesai (opsional)" id="project-end">
				<Input id="project-end" type="date" min={form.starts_on} bind:value={form.ends_on} />
			</Field>
			<Field label="Pantau K3 tiap (hari)" id="project-pcra">
				<Input id="project-pcra" type="number" min={1} max={90} bind:value={form.pcra_every_days} />
			</Field>
			<Field label="Pantau PPI tiap (hari)" id="project-icra">
				<Input id="project-icra" type="number" min={1} max={90} bind:value={form.icra_every_days} />
			</Field>
			<Field label="Status" id="project-status">
				<Select id="project-status" bind:value={form.status}>
					{#each ['planned', 'running', 'stopped', 'finished'] as const as s (s)}
						<option value={s}>{t(`quality.project.status.${s}`)}</option>
					{/each}
				</Select>
			</Field>
		</div>
		<Field label="Catatan (opsional)" id="project-note">
			<Textarea id="project-note" rows={2} maxlength={1000} bind:value={form.note} />
		</Field>
		<FormActions loading={busy} oncancel={onclose} />
	</form>
</Dialog>
