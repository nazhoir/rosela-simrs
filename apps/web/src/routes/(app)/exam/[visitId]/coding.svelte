<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The ICD-10 diagnoses and ICD-9-CM procedures of a visit. An entry is
     never deleted, only taken out with a reason. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
	import { Badge, Button, Dialog, Field, Input, Select } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import CodeSearch from '#lib/components/code-search.svelte';
	import FormActions from '#lib/components/form-actions.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import { session } from '#lib/session.svelte.js';

	let {
		rec,
		hasPrimary,
		onchange
	}: { rec: Schemas['ClinicalRecord']; hasPrimary: boolean; onchange: () => void } = $props();

	const facility_id = session.facilityId!;
	const visit_id = $derived(rec.visit.id);
	let failure = $state<string | null>(null);
	let busy = $state(false);
	const editable = $derived(rec.editable && session.can('emr.diagnosis.write'));
	let dialog = $state<'diagnosis' | 'remove' | null>(null);
	/** The diagnosis picked in the dialog, not saved yet. */
	let code = $state<Schemas['Icd10Code'] | null>(null);
	let kind = $state<'primary' | 'secondary'>('primary');
	let caseStatus = $state<'new' | 'old'>('new');
	let removing = $state<{ what: 'diagnosis' | 'procedure'; id: string; code: string } | null>(null);
	let removeReason = $state('');

	function close() {
		dialog = null;
		failure = null;
	}

	async function searchIcd10(q: string) {
		const { data } = await api.GET('/api/v1/terminology/icd10', { params: { query: { q } } });
		return data?.items ?? [];
	}
	async function searchIcd9(q: string) {
		const { data } = await api.GET('/api/v1/terminology/icd9cm', { params: { query: { q } } });
		return data?.items ?? [];
	}
	function openDiagnosis() {
		failure = null;
		code = null;
		kind = hasPrimary ? 'secondary' : 'primary';
		caseStatus = 'new';
		dialog = 'diagnosis';
	}

	async function addDiagnosis(e: SubmitEvent) {
		e.preventDefault();
		if (!code) return;
		failure = null;
		busy = true;
		const { error } = await api.POST(
			'/api/v1/facilities/{facility_id}/visits/{visit_id}/diagnoses',
			{
				params: { path: { facility_id, visit_id } },
				body: { code: code.code, kind, case_status: caseStatus }
			}
		);
		busy = false;
		if (error) {
			failure = errorText(error);
			return;
		}
		close();
		onchange();
	}

	function startRemove(what: 'diagnosis' | 'procedure', id: string, removed: string) {
		failure = null;
		removing = { what, id, code: removed };
		removeReason = '';
		dialog = 'remove';
	}

	async function remove(e: SubmitEvent) {
		e.preventDefault();
		if (!removing) return;
		busy = true;
		const body = { reason: removeReason };
		const { error } =
			removing.what === 'diagnosis'
				? await api.POST(
						'/api/v1/facilities/{facility_id}/visits/{visit_id}/diagnoses/{diagnosis_id}/remove',
						{ params: { path: { facility_id, visit_id, diagnosis_id: removing.id } }, body }
					)
				: await api.POST(
						'/api/v1/facilities/{facility_id}/visits/{visit_id}/procedures/{procedure_id}/remove',
						{ params: { path: { facility_id, visit_id, procedure_id: removing.id } }, body }
					);
		busy = false;
		if (error) {
			failure = errorText(error);
			return;
		}
		close();
		onchange();
	}

	async function addProcedure(c: Schemas['Icd10Code']) {
		failure = null;
		const { error } = await api.POST(
			'/api/v1/facilities/{facility_id}/visits/{visit_id}/procedures',
			{ params: { path: { facility_id, visit_id } }, body: { code: c.code, quantity: 1 } }
		);
		if (error) failure = errorText(error);
		onchange();
	}
</script>

<FormError message={dialog ? null : failure} />
<section class="grid gap-3 rounded-xl border bg-card p-5">
	<h2 class="text-lg font-bold">Diagnosis ICD-10</h2>
	<ul class="grid gap-2">
		{#each rec.diagnoses as d (d.id)}
			<li
				class="flex flex-wrap items-center justify-between gap-2 rounded-lg border px-3 py-2 {d.removed_at
					? 'opacity-60'
					: ''}"
			>
				<span class={d.removed_at ? 'line-through' : ''}>
					<span class="font-mono font-semibold">{d.code}</span>
					{d.display}
				</span>
				<span class="flex items-center gap-2">
					<Badge tone={d.kind === 'primary' ? 'primary' : 'neutral'}>
						{t(`diagnosis.kind.${d.kind}`)}
					</Badge>
					<span class="text-xs text-muted-foreground">
						{t(`diagnosis.case.${d.case_status}`)}
					</span>
					{#if d.removed_at}
						<span class="text-xs text-muted-foreground">Dikeluarkan: {d.removed_reason}</span>
					{:else if editable}
						<Button
							size="sm"
							variant="ghost"
							onclick={() => startRemove('diagnosis', d.id, d.code)}
						>
							Keluarkan
						</Button>
					{/if}
				</span>
			</li>
		{:else}
			<li class="text-sm text-muted-foreground">Belum ada diagnosis.</li>
		{/each}
	</ul>
	{#if editable}
		<div>
			<Button size="sm" variant="outline" onclick={openDiagnosis}>Tambah diagnosis</Button>
		</div>
	{/if}
</section>

<section class="grid gap-3 rounded-xl border bg-card p-5">
	<h2 class="text-lg font-bold">Tindakan ICD-9-CM</h2>
	<ul class="grid gap-2">
		{#each rec.procedures as p (p.id)}
			<li
				class="flex flex-wrap items-center justify-between gap-2 rounded-lg border px-3 py-2 {p.removed_at
					? 'opacity-60'
					: ''}"
			>
				<span class={p.removed_at ? 'line-through' : ''}>
					<span class="font-mono font-semibold">{p.code}</span>
					{p.display} × {p.quantity}
				</span>
				{#if p.removed_at}
					<span class="text-xs text-muted-foreground">Dikeluarkan: {p.removed_reason}</span>
				{:else if editable}
					<Button size="sm" variant="ghost" onclick={() => startRemove('procedure', p.id, p.code)}>
						Keluarkan
					</Button>
				{/if}
			</li>
		{:else}
			<li class="text-sm text-muted-foreground">Belum ada tindakan.</li>
		{/each}
	</ul>
	{#if editable}
		<CodeSearch
			id="icd9"
			label="Cari kode atau nama tindakan"
			search={searchIcd9}
			pick={addProcedure}
			key={(c) => c.code}
		>
			{#snippet item(c)}<span class="font-mono font-semibold">{c.code}</span>
				{c.display}{/snippet}
		</CodeSearch>
	{/if}
</section>

<Dialog open={dialog === 'diagnosis'} title="Tambah diagnosis" error={failure} onclose={close}>
	<form class="grid gap-4" onsubmit={addDiagnosis}>
		{#if code}
			<p class="flex flex-wrap items-center justify-between gap-2 rounded-lg border px-3 py-2">
				<span><span class="font-mono font-semibold">{code.code}</span> {code.display}</span>
				<Button size="sm" variant="ghost" onclick={() => (code = null)}>Ganti</Button>
			</p>
		{:else}
			<CodeSearch
				inline
				id="icd10"
				label="Cari kode atau nama penyakit"
				search={searchIcd10}
				pick={(c) => (code = c)}
				key={(c) => c.code}
			>
				{#snippet item(c)}<span class="font-mono font-semibold">{c.code}</span>
					{c.display}{/snippet}
			</CodeSearch>
		{/if}
		<div class="grid gap-4 sm:grid-cols-2">
			<Field label="Jenis" id="dx_kind">
				<Select id="dx_kind" bind:value={kind} disabled={hasPrimary}>
					<option value="primary">Primer</option>
					<option value="secondary">Sekunder</option>
				</Select>
			</Field>
			<Field label="Kasus" id="dx_case">
				<Select id="dx_case" bind:value={caseStatus}>
					<option value="new">Kasus baru</option>
					<option value="old">Kasus lama</option>
				</Select>
			</Field>
		</div>
		<FormActions label="Tambah diagnosis" loading={busy} disabled={!code} oncancel={close} />
	</form>
</Dialog>

<Dialog
	open={dialog === 'remove'}
	title="Keluarkan {removing?.code ?? ''}"
	size="sm"
	error={failure}
	onclose={close}
>
	<form class="grid gap-4" onsubmit={remove}>
		<Field label="Alasan mengeluarkan" id="remove_reason">
			<Input id="remove_reason" bind:value={removeReason} />
		</Field>
		<FormActions
			label="Keluarkan"
			loading={busy}
			disabled={!removeReason.trim()}
			oncancel={close}
		/>
	</form>
</Dialog>
