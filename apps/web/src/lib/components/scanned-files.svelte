<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Scanned documents: add one, look at a picture, save a PDF, take one out
     with a reason. Where they are kept is up to the caller; `add` and
     `remove` return the text of an error, or nothing when it worked. -->
<script lang="ts" generics="T extends { id: string; title: string; media_type: string }">
	import { errorText, t } from '@rosela/i18n';
	import { Button, Card, Dialog, Field, Input } from '@rosela/ui';
	import type { Snippet } from 'svelte';
	import { downloadBlob, readBase64 } from '#lib/browser.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import ReasonDialog from '#lib/components/reason-dialog.svelte';

	let {
		heading = 'Berkas digital',
		items,
		canManage,
		failure,
		detail,
		fields,
		fetch,
		add,
		remove
	}: {
		heading?: string;
		items: T[];
		canManage: boolean;
		/** Why the list could not be read. */
		failure: string | null;
		/** The small line below a title. */
		detail: (item: T) => string;
		/** Further fields of the form. */
		fields: Snippet;
		fetch: (item: T) => Promise<{ data?: unknown; error?: unknown }>;
		add: (title: string, content: string) => Promise<string | null>;
		remove: (item: T, reason: string) => Promise<string | null>;
	} = $props();

	const MAX_SIZE = 10 * 1024 * 1024;
	let adding = $state(false);
	let title = $state('');
	let file = $state<File | null>(null);
	let removing = $state<T | null>(null);
	let picture = $state<{ title: string; url: string } | null>(null);
	let problem = $state<string | null>(null);
	let busy = $state(false);

	function start() {
		title = '';
		file = null;
		problem = null;
		adding = true;
	}

	function choose(e: Event & { currentTarget: HTMLInputElement }) {
		file = e.currentTarget.files?.[0] ?? null;
		if (file && !title) title = file.name.replace(/\.[^.]+$/, '');
		problem = file && file.size > MAX_SIZE ? t('emr.file_too_large') : null;
	}

	async function save(e: SubmitEvent) {
		e.preventDefault();
		if (!file) return;
		busy = true;
		problem = await add(title, await readBase64(file));
		busy = false;
		if (!problem) adding = false;
	}

	async function open(item: T) {
		const { data, error } = await fetch(item);
		problem = data ? null : errorText(error);
		if (!data) return;
		const blob = new Blob([data as Blob], { type: item.media_type });
		if (item.media_type.startsWith('image/'))
			picture = {
				title: item.title,
				url: `data:${item.media_type};base64,${await readBase64(blob)}`
			};
		else downloadBlob(`${item.title}.pdf`, blob);
	}
</script>

<Card title={heading} contentClass="grid gap-3">
	<FormError message={adding ? null : (problem ?? failure)} />
	<ul class="grid gap-2 text-sm">
		{#each items as f (f.id)}
			<li class="flex flex-wrap items-center justify-between gap-2 rounded-lg border px-3 py-2">
				<span class="min-w-0">
					<span class="font-medium">{f.title}</span>
					<span class="block text-xs text-muted-foreground">{detail(f)}</span>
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

<Dialog bind:open={adding} title="Unggah berkas" error={problem}>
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
		{@render fields()}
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
		act={(reason) => remove(removing!, reason)}
		onclose={() => (removing = null)}
	/>
{/if}
