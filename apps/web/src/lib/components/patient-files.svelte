<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Scanned documents of a patient: add one, look at a picture, save a PDF. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatDateTime, t } from '@rosela/i18n';
	import { Button, Card, Dialog, Field, Input, Select } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import { downloadBlob, readBase64 } from '#lib/browser.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import ReasonDialog from '#lib/components/reason-dialog.svelte';
	import { session } from '#lib/session.svelte.js';

	let { patientId, visitId }: { patientId: string; visitId?: string } = $props();
	const facility_id = session.facilityId!;
	const canManage = session.can('emr.file.manage');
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
	const MAX_SIZE = 10 * 1024 * 1024;
	let items = $state<Schemas['PatientFile'][]>([]);
	let adding = $state(false);
	let title = $state('');
	let category = $state<Schemas['FileCategory']>('identity');
	let file = $state<File | null>(null);
	let removing = $state<Schemas['PatientFile'] | null>(null);
	let picture = $state<{ title: string; url: string } | null>(null);
	let failure = $state<string | null>(null);
	let busy = $state(false);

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

	function start() {
		title = '';
		file = null;
		failure = null;
		adding = true;
	}

	function choose(e: Event & { currentTarget: HTMLInputElement }) {
		file = e.currentTarget.files?.[0] ?? null;
		if (file && !title) title = file.name.replace(/\.[^.]+$/, '');
		failure = file && file.size > MAX_SIZE ? t('emr.file_too_large') : null;
	}

	async function save(e: SubmitEvent) {
		e.preventDefault();
		if (!file) return;
		busy = true;
		const { error } = await api.POST(
			'/api/v1/facilities/{facility_id}/patients/{patient_id}/files',
			{
				params: { path: { facility_id, patient_id: patientId } },
				body: { visit_id: visitId, category, title, content: await readBase64(file) }
			}
		);
		busy = false;
		if (error) failure = errorText(error);
		else {
			adding = false;
			await load();
		}
	}

	async function open(f: Schemas['PatientFile']) {
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/files/{file_id}', {
			params: { path: { facility_id, file_id: f.id } },
			parseAs: 'blob'
		});
		if (!data) {
			failure = errorText(error);
			return;
		}
		const blob = new Blob([data as Blob], { type: f.media_type });
		if (f.media_type.startsWith('image/'))
			picture = {
				title: f.title,
				url: `data:${f.media_type};base64,${await readBase64(blob)}`
			};
		else downloadBlob(`${f.title}.pdf`, blob);
	}

	async function remove(reason: string) {
		const { error } = await api.POST('/api/v1/facilities/{facility_id}/files/{file_id}/remove', {
			params: { path: { facility_id, file_id: removing!.id } },
			body: { reason }
		});
		if (error) return errorText(error);
		await load();
		return null;
	}
</script>

<Card title="Berkas digital" contentClass="grid gap-3">
	<FormError message={adding ? null : failure} />
	<ul class="grid gap-2 text-sm">
		{#each items as f (f.id)}
			<li class="flex flex-wrap items-center justify-between gap-2 rounded-lg border px-3 py-2">
				<span class="min-w-0">
					<span class="font-medium">{f.title}</span>
					<span class="block text-xs text-muted-foreground">
						{t(`emr.file.category.${f.category}`)} · {formatDateTime(f.uploaded_at)} · {f.uploaded_by_name}
					</span>
				</span>
				<span class="flex gap-1">
					<Button size="sm" variant="outline" onclick={() => open(f)}>
						{f.media_type === 'application/pdf' ? 'Unduh' : 'Lihat'}
					</Button>
					{#if canManage}
						<Button size="sm" variant="ghost" onclick={() => (removing = f)}>Hapus</Button>
					{/if}
				</span>
			</li>
		{:else}
			<li class="text-muted-foreground">Belum ada berkas.</li>
		{/each}
	</ul>
	{#if canManage}
		<div><Button size="sm" variant="outline" onclick={start}>Unggah berkas</Button></div>
	{/if}
</Card>

<Dialog bind:open={adding} title="Unggah berkas" error={failure}>
	<form class="grid gap-4" onsubmit={save}>
		<Field label="Berkas" id="file" hint="PDF, JPEG, PNG atau WebP, paling besar 10 MB.">
			<Input
				id="file"
				type="file"
				accept="application/pdf,image/jpeg,image/png,image/webp"
				onchange={choose}
			/>
		</Field>
		<Field label="Judul" id="file-title">
			<Input id="file-title" maxlength={200} bind:value={title} />
		</Field>
		<Field label="Jenis" id="file-category">
			<Select id="file-category" bind:value={category}>
				{#each categories as c (c)}<option value={c}>{t(`emr.file.category.${c}`)}</option>{/each}
			</Select>
		</Field>
		<FormActions
			label="Unggah"
			loading={busy}
			disabled={!file || file.size > MAX_SIZE || !title.trim()}
			oncancel={() => (adding = false)}
		/>
	</form>
</Dialog>

<Dialog
	open={picture !== null}
	title={picture?.title ?? ''}
	size="xl"
	onclose={() => (picture = null)}
>
	{#if picture}<img src={picture.url} alt={picture.title} class="mx-auto max-h-[75vh]" />{/if}
</Dialog>
{#if removing}
	<ReasonDialog
		title="Hapus berkas"
		description="{removing.title}. Alasannya tersimpan di log audit."
		label="Hapus berkas"
		act={remove}
		onclose={() => (removing = null)}
	/>
{/if}
