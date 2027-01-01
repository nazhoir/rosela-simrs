<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Adds a title or changes one, with the file of an e-book. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
	import { Checkbox, Dialog, Field, Input, Select } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import { readBase64 } from '#lib/browser.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import { given } from '#lib/forms.js';
	import { session } from '#lib/session.svelte.js';

	let {
		title,
		onclose,
		saved
	}: { title: Schemas['LibraryTitle'] | null; onclose: () => void; saved: () => void } = $props();

	const facility_id = session.facilityId!;
	const kinds = ['book', 'journal', 'disc', 'video', 'research', 'ebook', 'other'] as const;
	// svelte-ignore state_referenced_locally
	const b = title;
	let form = $state({
		code: b?.code ?? '',
		kind: b?.kind ?? ('book' as Schemas['LibraryKind']),
		name: b?.name ?? '',
		author: b?.author ?? '',
		publisher: b?.publisher ?? '',
		category: b?.category ?? '',
		published_in: String(b?.published_in ?? ''),
		isbn: b?.isbn ?? '',
		pages: String(b?.pages ?? ''),
		note: b?.note ?? '',
		is_active: b?.is_active ?? true
	});
	/** The title once it is saved, so that a failed file can be sent again. */
	let id = $state(b?.id ?? '');
	let file = $state<File | null>(null);
	let words = $state<Schemas['LibraryWords'] | null>(null);
	let failure = $state<string | null>(null);
	let busy = $state(false);

	const withFile = $derived(form.kind === 'ebook' || form.kind === 'research');
	const fields = [
		['author', 'Pengarang'],
		['publisher', 'Penerbit'],
		['category', 'Kategori']
	] as const;

	$effect(() => {
		void api
			.GET('/api/v1/facilities/{facility_id}/library/words', { params: { path: { facility_id } } })
			.then(({ data }) => (words = data ?? null));
	});

	async function send(): Promise<string | null> {
		const body = {
			code: form.code,
			kind: form.kind,
			name: form.name,
			author: given(form.author),
			publisher: given(form.publisher),
			category: given(form.category),
			published_in: Number(form.published_in) || undefined,
			isbn: given(form.isbn),
			pages: Number(form.pages) || undefined,
			note: given(form.note),
			is_active: form.is_active
		};
		const { data, error } = id
			? await api.PUT('/api/v1/facilities/{facility_id}/library/titles/{title_id}', {
					params: { path: { facility_id, title_id: id } },
					body
				})
			: await api.POST('/api/v1/facilities/{facility_id}/library/titles', {
					params: { path: { facility_id } },
					body
				});
		if (!data) return errorText(error);
		id = data.id;
		if (!file || !withFile) return null;
		const sent = await api.PUT('/api/v1/facilities/{facility_id}/library/titles/{title_id}/file', {
			params: { path: { facility_id, title_id: id } },
			body: { content: await readBase64(file) }
		});
		return sent.error ? errorText(sent.error) : null;
	}

	async function save(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		failure = await send();
		busy = false;
		if (failure) return;
		saved();
		onclose();
	}
</script>

<Dialog open title={title ? 'Ubah judul' : 'Tambah judul'} size="lg" error={failure} {onclose}>
	<form class="grid gap-4" onsubmit={save}>
		<Field label="Judul" id="title-name">
			<Input id="title-name" bind:value={form.name} required autocomplete="off" />
		</Field>
		<div class="grid gap-4 sm:grid-cols-2">
			<Field label="Kode" id="title-code">
				<Input id="title-code" bind:value={form.code} required autocomplete="off" />
			</Field>
			<Field label="Jenis" id="title-kind">
				<Select id="title-kind" bind:value={form.kind}>
					{#each kinds as k (k)}<option value={k}>{t(`library.kind.${k}`)}</option>{/each}
				</Select>
			</Field>
			{#each fields as [key, label] (key)}
				<Field {label} id="title-{key}">
					<Input id="title-{key}" bind:value={form[key]} list="title-{key}-words" />
					<datalist id="title-{key}-words">
						{#each words?.[key] ?? [] as w (w)}<option value={w}></option>{/each}
					</datalist>
				</Field>
			{/each}
			<Field label="Tahun terbit" id="title-year">
				<Input id="title-year" bind:value={form.published_in} inputmode="numeric" maxlength={4} />
			</Field>
			<Field label="ISBN" id="title-isbn">
				<Input id="title-isbn" bind:value={form.isbn} autocomplete="off" />
			</Field>
			<Field label="Jumlah halaman" id="title-pages">
				<Input id="title-pages" bind:value={form.pages} inputmode="numeric" />
			</Field>
		</div>
		{#if withFile}
			<Field
				label="Berkas"
				id="title-file"
				hint={title?.has_file ? 'Berkas baru menggantikan yang lama.' : 'PDF atau gambar.'}
			>
				<input
					id="title-file"
					type="file"
					accept="application/pdf,image/jpeg,image/png"
					class="text-sm"
					onchange={(e) => (file = e.currentTarget.files?.[0] ?? null)}
				/>
			</Field>
		{/if}
		<Field label="Catatan" id="title-note">
			<Input id="title-note" bind:value={form.note} autocomplete="off" />
		</Field>
		<label class="flex items-center gap-2 text-sm">
			<Checkbox bind:checked={form.is_active} /> Masih dipakai
		</label>
		<FormActions label="Simpan judul" loading={busy} oncancel={onclose} />
	</form>
</Dialog>
