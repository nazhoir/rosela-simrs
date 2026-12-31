<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- What the library has. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
	import { Badge, Button, Card, DataTable, Field, Input, Select, Table } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import { downloadBlob } from '#lib/browser.js';
	import FormError from '#lib/components/form-error.svelte';
	import { given } from '#lib/forms.js';
	import { session } from '#lib/session.svelte.js';
	import Copies from './copies.svelte';
	import TitleDialog from './title-dialog.svelte';

	type Row = Schemas['LibraryTitle'];
	const facility_id = session.facilityId!;
	const manages = session.can('library.loan.manage');
	const kinds = ['book', 'journal', 'disc', 'video', 'research', 'ebook', 'other'] as const;
	let q = $state('');
	let kind = $state<Schemas['LibraryKind'] | ''>('');
	let rows = $state<Row[]>([]);
	let editing = $state<Row | 'new' | null>(null);
	let showing = $state<Row | null>(null);
	let failure = $state<string | null>(null);

	async function load() {
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/library/titles', {
			params: { path: { facility_id }, query: { q: given(q), kind: kind || undefined } }
		});
		failure = error ? errorText(error) : null;
		if (data) rows = data.items;
	}
	$effect(() => {
		void [q, kind];
		const timer = setTimeout(load, 250);
		return () => clearTimeout(timer);
	});

	async function open(b: Row) {
		const { data, error } = await api.GET(
			'/api/v1/facilities/{facility_id}/library/titles/{title_id}/file',
			{ params: { path: { facility_id, title_id: b.id } }, parseAs: 'blob' }
		);
		failure = data ? null : errorText(error);
		if (!data) return;
		const file = data as Blob;
		const ending = file.type === 'application/pdf' ? 'pdf' : file.type.split('/')[1];
		downloadBlob(`${b.code}.${ending}`, file);
	}
	const about = (b: Row) => [b.author, b.publisher, b.published_in].filter(Boolean).join(', ');
</script>

<FormError message={failure} />
<Card>
	<div class="mb-3 flex flex-wrap items-end gap-3">
		<div class="min-w-56 flex-1">
			<Field label="Cari judul, pengarang, ISBN atau kategori" id="library-q">
				<Input id="library-q" bind:value={q} />
			</Field>
		</div>
		<Field label="Jenis" id="library-kind">
			<Select id="library-kind" bind:value={kind}>
				<option value="">Semua</option>
				{#each kinds as k (k)}<option value={k}>{t(`library.kind.${k}`)}</option>{/each}
			</Select>
		</Field>
		{#if manages}<Button onclick={() => (editing = 'new')}>Tambah judul</Button>{/if}
	</div>
	<DataTable
		columns={['Judul', 'Kategori', 'Jenis', 'Tersedia', '']}
		{rows}
		empty="Tidak ada judul yang cocok."
	>
		{#snippet row(b)}
			<Table.Cell class="px-3 py-2">
				<p class="font-medium">
					{b.name}
					{#if !b.is_active}<Badge>Tidak dipakai</Badge>{/if}
				</p>
				<p class="text-xs text-muted-foreground">{about(b)}</p>
				<p class="font-mono text-xs text-muted-foreground">{b.code}</p>
			</Table.Cell>
			<Table.Cell class="px-3 py-2">{b.category ?? '-'}</Table.Cell>
			<Table.Cell class="px-3 py-2">{t(`library.kind.${b.kind}`)}</Table.Cell>
			<Table.Cell class="px-3 py-2 tabular-nums">
				{b.kind === 'ebook' ? '-' : `${b.available} dari ${b.copies}`}
			</Table.Cell>
			<Table.Cell class="px-3 py-2 text-right">
				{#if b.has_file}
					<Button size="sm" variant="ghost" onclick={() => open(b)}>Unduh</Button>
				{/if}
				{#if b.kind !== 'ebook'}
					<Button size="sm" variant="ghost" onclick={() => (showing = b)}>Eksemplar</Button>
				{/if}
				{#if manages}
					<Button size="sm" variant="ghost" onclick={() => (editing = b)}>Ubah</Button>
				{/if}
			</Table.Cell>
		{/snippet}
	</DataTable>
</Card>

{#if editing}
	<TitleDialog
		title={editing === 'new' ? null : editing}
		onclose={() => (editing = null)}
		saved={load}
	/>
{/if}
{#if showing}
	<Copies title={showing} onclose={() => (showing = null)} changed={load} />
{/if}
