<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Writes or changes an announcement for the patient portal. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText } from '@rosela/i18n';
	import { Dialog, Field, Input, Textarea } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import { today } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';

	let {
		announcement,
		onclose,
		onsaved
	}: {
		announcement: Schemas['Announcement'] | null;
		onclose: () => void;
		onsaved: () => void;
	} = $props();

	const facility_id = session.facilityId!;
	// svelte-ignore state_referenced_locally
	let form = $state({
		title: announcement?.title ?? '',
		body: announcement?.body ?? '',
		starts_on: announcement?.starts_on ?? today(),
		ends_on: announcement?.ends_on ?? ''
	});
	let failure = $state<string | null>(null);
	let busy = $state(false);

	async function save(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const body = { ...form, ends_on: form.ends_on || undefined };
		const { error } = announcement
			? await api.PUT('/api/v1/facilities/{facility_id}/portal/announcements/{announcement_id}', {
					params: { path: { facility_id, announcement_id: announcement.id } },
					body
				})
			: await api.POST('/api/v1/facilities/{facility_id}/portal/announcements', {
					params: { path: { facility_id } },
					body
				});
		busy = false;
		if (error) failure = errorText(error);
		else onsaved();
	}
</script>

<Dialog
	open
	title={announcement ? 'Ubah pengumuman' : 'Tulis pengumuman'}
	size="lg"
	error={failure}
	{onclose}
>
	<form class="grid gap-4" onsubmit={save}>
		<Field label="Judul" id="title">
			<Input id="title" maxlength={150} bind:value={form.title} />
		</Field>
		<Field label="Isi" id="body">
			<Textarea id="body" rows={6} maxlength={5000} bind:value={form.body} />
		</Field>
		<div class="grid gap-3 sm:grid-cols-2">
			<Field label="Tampil mulai" id="starts_on">
				<Input id="starts_on" type="date" bind:value={form.starts_on} />
			</Field>
			<Field label="Sampai (opsional)" id="ends_on">
				<Input id="ends_on" type="date" min={form.starts_on} bind:value={form.ends_on} />
			</Field>
		</div>
		<FormActions
			loading={busy}
			disabled={!form.title.trim() || !form.body.trim() || !form.starts_on}
			oncancel={onclose}
		/>
	</form>
</Dialog>
