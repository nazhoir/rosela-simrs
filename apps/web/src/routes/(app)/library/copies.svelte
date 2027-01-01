<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The copies of a title: where they are and who has them. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatRupiah, t } from '@rosela/i18n';
	import { Badge, Button, DataTable, Dialog, Field, Input, Select, Table } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import { given } from '#lib/forms.js';
	import { formatDate } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';
	import { rupiahInput } from '../cashier/money.js';

	let {
		title,
		onclose,
		changed
	}: { title: Schemas['LibraryTitle']; onclose: () => void; changed: () => void } = $props();

	const facility_id = session.facilityId!;
	const manages = session.can('library.loan.manage');
	const tones = { good: 'success', damaged: 'neutral', lost: 'danger' } as const;
	const blank = {
		number: '',
		source: 'purchase' as Schemas['LibrarySource'],
		acquired_on: '',
		price: '',
		condition: 'good' as Schemas['LibraryCondition'],
		room: '',
		shelf: '',
		box_no: ''
	};
	let rows = $state<Schemas['LibraryCopy'][]>([]);
	let words = $state<Schemas['LibraryWords'] | null>(null);
	/** The copy being changed, or 'new'. */
	let editing = $state<string | null>(null);
	let form = $state({ ...blank });
	let failure = $state<string | null>(null);
	let busy = $state(false);
	const places = [
		['room', 'Ruang'],
		['shelf', 'Rak'],
		['box_no', 'Kotak']
	] as const;

	async function load() {
		const { data, error } = await api.GET(
			'/api/v1/facilities/{facility_id}/library/titles/{title_id}/copies',
			{ params: { path: { facility_id, title_id: title.id } } }
		);
		failure = error ? errorText(error) : null;
		if (data) rows = data.items;
	}
	$effect(() => {
		void load();
		if (manages)
			void api
				.GET('/api/v1/facilities/{facility_id}/library/words', {
					params: { path: { facility_id } }
				})
				.then(({ data }) => (words = data ?? null));
	});

	function edit(k: Schemas['LibraryCopy'] | null) {
		editing = k?.id ?? 'new';
		form = k
			? {
					number: k.number,
					source: k.source,
					acquired_on: k.acquired_on ?? '',
					price: k.price ? String(Number(k.price)).replace('.', ',') : '',
					condition: k.condition,
					room: k.room ?? '',
					shelf: k.shelf ?? '',
					box_no: k.box_no ?? ''
				}
			: { ...blank };
	}

	async function save(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const body = {
			number: form.number,
			source: form.source,
			acquired_on: form.acquired_on || undefined,
			price: rupiahInput(form.price) || undefined,
			condition: form.condition,
			room: given(form.room),
			shelf: given(form.shelf),
			box_no: given(form.box_no)
		};
		const { data, error } =
			editing === 'new'
				? await api.POST('/api/v1/facilities/{facility_id}/library/titles/{title_id}/copies', {
						params: { path: { facility_id, title_id: title.id } },
						body
					})
				: await api.PUT('/api/v1/facilities/{facility_id}/library/copies/{copy_id}', {
						params: { path: { facility_id, copy_id: editing! } },
						body
					});
		busy = false;
		failure = data ? null : errorText(error);
		if (!data) return;
		editing = null;
		await load();
		changed();
	}
	const where = (k: Schemas['LibraryCopy']) => [k.room, k.shelf, k.box_no].filter(Boolean);
</script>

<Dialog open title="Eksemplar {title.name}" size="lg" error={failure} {onclose}>
	{#if editing}
		<form class="grid gap-4" onsubmit={save}>
			<div class="grid gap-4 sm:grid-cols-2">
				<Field label="Nomor inventaris" id="copy-number" hint="Yang tercetak pada label.">
					<Input id="copy-number" bind:value={form.number} required autocomplete="off" />
				</Field>
				<Field label="Asal" id="copy-source">
					<Select id="copy-source" bind:value={form.source}>
						{#each ['purchase', 'grant', 'donation', 'unknown'] as const as s (s)}
							<option value={s}>{t(`library.source.${s}`)}</option>
						{/each}
					</Select>
				</Field>
				<Field label="Tanggal pengadaan" id="copy-day">
					<Input id="copy-day" type="date" bind:value={form.acquired_on} />
				</Field>
				<Field label="Harga (Rp)" id="copy-price">
					<Input id="copy-price" bind:value={form.price} inputmode="decimal" />
				</Field>
				<Field label="Keadaan" id="copy-condition">
					<Select id="copy-condition" bind:value={form.condition}>
						{#each ['good', 'damaged', 'lost'] as const as c (c)}
							<option value={c}>{t(`library.condition.${c}`)}</option>
						{/each}
					</Select>
				</Field>
				{#each places as [key, label] (key)}
					<Field {label} id="copy-{key}">
						<Input id="copy-{key}" bind:value={form[key]} list="copy-{key}-words" />
						<datalist id="copy-{key}-words">
							{#each words?.[key] ?? [] as w (w)}<option value={w}></option>{/each}
						</datalist>
					</Field>
				{/each}
			</div>
			<FormActions label="Simpan eksemplar" loading={busy} oncancel={() => (editing = null)} />
		</form>
	{:else}
		{#if manages}
			<div class="flex justify-end">
				<Button size="sm" onclick={() => edit(null)}>Tambah eksemplar</Button>
			</div>
		{/if}
		<DataTable
			columns={['Nomor', 'Tempat', 'Keadaan', 'Dipinjam', '']}
			{rows}
			empty="Belum ada eksemplar."
		>
			{#snippet row(k)}
				<Table.Cell class="px-3 py-2">
					<span class="font-mono text-xs">{k.number}</span>
					{#if k.price}
						<span class="block text-xs text-muted-foreground">{formatRupiah(k.price)}</span>
					{/if}
				</Table.Cell>
				<Table.Cell class="px-3 py-2">{where(k).join(', ') || '-'}</Table.Cell>
				<Table.Cell class="px-3 py-2">
					<Badge tone={tones[k.condition]}>{t(`library.condition.${k.condition}`)}</Badge>
				</Table.Cell>
				<Table.Cell class="px-3 py-2">
					{#if k.due_on}
						{k.lent_to ?? 'Dipinjam'}
						<span class="block text-xs text-muted-foreground">sampai {formatDate(k.due_on)}</span>
					{:else}-{/if}
				</Table.Cell>
				<Table.Cell class="px-3 py-2 text-right">
					{#if manages}
						<Button size="sm" variant="ghost" onclick={() => edit(k)}>Ubah</Button>
					{/if}
				</Table.Cell>
			{/snippet}
		</DataTable>
	{/if}
</Dialog>
