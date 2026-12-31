<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The codes that doctors, polyclinics, drugs and tariffs have at PCare or
     another BPJS service. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
	import { Button, Card, DataTable, Dialog, Field, Input, Select, Table } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import BpjsSearch from '#lib/components/bpjs-search.svelte';
	import FormActions from '#lib/components/form-actions.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import ViewSwitch from '#lib/components/view-switch.svelte';
	import { given } from '#lib/forms.js';
	import { session } from '#lib/session.svelte.js';

	type Kind = Schemas['MappedKind'];
	let {
		service,
		title,
		description,
		lookups
	}: {
		service: Schemas['BpjsService'];
		title: string;
		description?: string;
		/** What is mapped, and the reference its code is found in. */
		lookups: Partial<Record<Kind, Schemas['BpjsLookup']>>;
	} = $props();

	const facility_id = session.facilityId!;
	const kinds = $derived(Object.keys(lookups) as Kind[]);
	// svelte-ignore state_referenced_locally
	let kind = $state<Kind>(kinds[0]!);
	let rows = $state<Schemas['ServiceCode'][]>([]);
	let q = $state('');
	let editing = $state<Schemas['ServiceCode'] | null>(null);
	let form = $state({ code: '', name: '' });
	let care = $state('10');
	let failure = $state<string | null>(null);
	let busy = $state(false);

	async function load(of: Kind, text: string) {
		const { data, error } = await api.GET(
			'/api/v1/facilities/{facility_id}/bpjs/codes/{service}/{kind}',
			{ params: { path: { facility_id, service, kind: of }, query: { q: given(text) } } }
		);
		if (of !== kind) return;
		rows = data?.items ?? [];
		failure = error ? errorText(error) : null;
	}
	$effect(() => {
		void load(kind, '');
	});

	async function save(e: SubmitEvent) {
		e.preventDefault();
		if (!editing) return;
		busy = true;
		const { error } = await api.PUT(
			'/api/v1/facilities/{facility_id}/bpjs/codes/{service}/{kind}/{local_id}',
			{
				params: { path: { facility_id, service, kind, local_id: editing.id } },
				body: { code: given(form.code), name: given(form.name) }
			}
		);
		busy = false;
		failure = error ? errorText(error) : null;
		if (error) return;
		editing = null;
		await load(kind, q);
	}
</script>

<Card {title} {description} contentClass="grid gap-3">
	<div class="flex flex-wrap items-end justify-between gap-3">
		<ViewSwitch
			bind:value={kind}
			views={kinds.map((k) => [k, t(`bpjs.mapped.${k}`)] as const)}
			label="Yang dipadankan"
		/>
		<form
			class="flex items-end gap-2"
			onsubmit={(e) => {
				e.preventDefault();
				void load(kind, q);
			}}
		>
			<Field label="Cari nama" id="codes-{service}-q">
				<Input id="codes-{service}-q" type="search" bind:value={q} />
			</Field>
			<Button type="submit" variant="outline">Cari</Button>
		</form>
	</div>
	<FormError message={editing ? null : failure} />
	<DataTable columns={['Nama', 'Kode', 'Nama di BPJS', '']} {rows}>
		{#snippet row(x)}
			<Table.Cell class="px-3 py-2">{x.name}</Table.Cell>
			<Table.Cell class="px-3 py-2 {x.code ? 'font-mono' : 'text-muted-foreground'}">
				{x.code ?? 'Belum ada'}
			</Table.Cell>
			<Table.Cell class="px-3 py-2">{x.code_name ?? '-'}</Table.Cell>
			<Table.Cell class="px-3 py-2 text-right">
				<Button
					size="sm"
					variant="ghost"
					onclick={() => {
						form = { code: x.code ?? '', name: x.code_name ?? '' };
						failure = null;
						editing = x;
					}}
				>
					Ubah
				</Button>
			</Table.Cell>
		{/snippet}
	</DataTable>
	{#if rows.length >= 100}
		<p class="text-xs text-muted-foreground">
			Tampil 100 pertama, yang belum punya kode lebih dulu. Cari namanya untuk yang lain.
		</p>
	{/if}
</Card>

<Dialog
	open={!!editing}
	title="Kode {editing?.name ?? ''}"
	error={failure}
	onclose={() => (editing = null)}
>
	{#if editing}
		<form class="grid gap-3" onsubmit={save}>
			{#if kind === 'procedure'}
				<Field label="Perawatan" id="code-care">
					<Select id="code-care" bind:value={care}>
						{#each ['10', '20', '50'] as c (c)}
							<option value={c}>{t(`bpjs.lookup_choice.care.${c}`)}</option>
						{/each}
					</Select>
				</Field>
			{/if}
			<BpjsSearch
				id="code-search"
				label="Cari di BPJS"
				lookup={lookups[kind]!}
				query={kind === 'procedure' ? { care } : {}}
				whole={kind !== 'drug'}
				onpick={(x) => (form = x)}
			/>
			<div class="grid gap-3 sm:grid-cols-2">
				<Field label="Kode" id="code-code">
					<Input id="code-code" bind:value={form.code} />
				</Field>
				<Field label="Nama di BPJS (opsional)" id="code-name">
					<Input id="code-name" bind:value={form.name} />
				</Field>
			</div>
			<FormActions loading={busy} oncancel={() => (editing = null)} />
		</form>
	{/if}
</Dialog>
