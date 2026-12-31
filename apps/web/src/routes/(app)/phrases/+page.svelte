<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The facility's own nursing problems with their plans, and the templates
     of reports, education and check-up results. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
	import { Button, Card, Checkbox, Dialog, Field, Input, Select, Textarea } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import ActiveBadge from '#lib/components/active-badge.svelte';
	import FormActions from '#lib/components/form-actions.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import { given } from '#lib/forms.js';
	import { session } from '#lib/session.svelte.js';

	const lists = [
		'nursing_adult',
		'nursing_child',
		'nursing_neonate',
		'nursing_geriatric',
		'nursing_emergency',
		'nursing_icu',
		'nursing_picu',
		'nursing_nicu',
		'nursing_psychiatric',
		'nursing_dental',
		'nursing_eye',
		'examination',
		'radiology_report',
		'operation_report',
		'education',
		'checkup_conclusion',
		'checkup_advice',
		'consent'
	];
	const facility_id = session.facilityId!;
	const canManage = session.can('emr.phrase.manage');
	let list = $state(lists[0]!);
	let phrases = $state<Schemas['Phrase'][]>([]);
	let editing = $state<{ id: string | null; parent: Schemas['Phrase'] | null } | null>(null);
	let draft = $state({ title: '', body: '', is_active: true });
	let failure = $state<string | null>(null);
	let busy = $state(false);

	const nursing = $derived(list.startsWith('nursing_'));
	/** Phrases are their title; the rest are templates with a text. */
	const withBody = $derived(!nursing && !list.startsWith('checkup_'));
	const top = $derived(phrases.filter((x) => !x.parent_id));

	async function load() {
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/phrases', {
			params: { path: { facility_id }, query: { list, all: true } }
		});
		phrases = data?.items ?? [];
		failure = data ? null : errorText(error);
	}
	$effect(() => {
		void list;
		void load();
	});

	function start(phrase: Schemas['Phrase'] | null, parent: Schemas['Phrase'] | null = null) {
		failure = null;
		editing = { id: phrase?.id ?? null, parent };
		draft = {
			title: phrase?.title ?? '',
			body: phrase?.body ?? '',
			is_active: phrase?.is_active ?? true
		};
	}

	async function save(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const body = {
			list,
			parent_id: editing?.parent?.id,
			title: draft.title,
			body: withBody ? given(draft.body) : undefined,
			is_active: draft.is_active
		};
		const { error } = editing?.id
			? await api.PUT('/api/v1/facilities/{facility_id}/phrases/{phrase_id}', {
					params: { path: { facility_id, phrase_id: editing.id } },
					body
				})
			: await api.POST('/api/v1/facilities/{facility_id}/phrases', {
					params: { path: { facility_id } },
					body
				});
		busy = false;
		failure = error ? errorText(error) : null;
		if (!error) {
			editing = null;
			await load();
		}
	}
</script>

{#snippet line(x: Schemas['Phrase'], parent: Schemas['Phrase'] | null)}
	<div class="flex flex-wrap items-start justify-between gap-2">
		<div class="min-w-0 flex-1">
			<p class={parent ? '' : 'font-medium'}>{x.title}</p>
			{#if x.body}
				<p class="line-clamp-3 whitespace-pre-line text-muted-foreground">{x.body}</p>
			{/if}
		</div>
		<span class="flex items-center gap-2">
			{#if !x.is_active}<ActiveBadge active={false} />{/if}
			{#if canManage}
				{#if nursing && !parent}
					<Button size="sm" variant="outline" onclick={() => start(null, x)}>Tambah rencana</Button>
				{/if}
				<Button size="sm" variant="ghost" onclick={() => start(x, parent)}>Ubah</Button>
			{/if}
		</span>
	</div>
{/snippet}

<div>
	<h1 class="text-2xl font-extrabold">{t('nav.phrases')}</h1>
	<p class="text-sm text-muted-foreground">
		Daftar milik fasilitas sendiri, dipakai di pengkajian, laporan dan edukasi. Bila memakai standar
		terbitan pihak lain, pastikan fasilitas punya izinnya.
	</p>
</div>
<div class="flex flex-wrap items-end gap-3">
	<Field label="Daftar" id="phrase-list">
		<Select id="phrase-list" bind:value={list}>
			{#each lists as x (x)}<option value={x}>{t(`form.phrases.${x}`)}</option>{/each}
		</Select>
	</Field>
	{#if canManage}<Button onclick={() => start(null)}>Tambah</Button>{/if}
</div>
<FormError message={editing ? null : failure} />
<Card>
	<ul class="grid gap-3 text-sm">
		{#each top as x (x.id)}
			<li class="grid gap-2 border-b pb-3 last:border-0 last:pb-0">
				{@render line(x, null)}
				{#each phrases.filter((y) => y.parent_id === x.id) as y (y.id)}
					<div class="ml-4 border-l pl-3">{@render line(y, x)}</div>
				{/each}
			</li>
		{:else}
			<li class="text-muted-foreground">Daftar ini masih kosong.</li>
		{/each}
	</ul>
</Card>

<Dialog
	bind:open={() => editing !== null, (open) => (editing = open ? editing : null)}
	title={editing?.id ? 'Ubah' : 'Tambah'}
	description={editing?.parent ? `Rencana untuk ${editing.parent.title}` : undefined}
	error={failure}
	onclose={() => (failure = null)}
>
	<form class="grid gap-4" onsubmit={save} novalidate>
		<Field label={withBody ? 'Nama template' : 'Isi'} id="phrase-title">
			<Input id="phrase-title" bind:value={draft.title} />
		</Field>
		{#if withBody}
			<Field label="Teks" id="phrase-body">
				<Textarea id="phrase-body" bind:value={draft.body} rows={8} />
			</Field>
		{/if}
		<label class="flex items-center gap-2 text-sm">
			<Checkbox bind:checked={draft.is_active} /> Dipakai
		</label>
		<FormActions loading={busy} oncancel={() => (editing = null)} />
	</form>
</Dialog>
