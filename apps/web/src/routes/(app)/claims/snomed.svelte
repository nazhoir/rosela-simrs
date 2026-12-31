<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- SNOMED CT terms for the diagnoses and procedures in use here. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
	import {
		Button,
		Card,
		Checkbox,
		DataTable,
		Dialog,
		Field,
		Input,
		Select,
		Table
	} from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import { session } from '#lib/session.svelte.js';

	type Row = Schemas['SnomedTerm'];
	const facility_id = session.facilityId!;
	const canCode = session.can('claim.claim.code');
	let kind = $state<Schemas['SnomedKind']>('diagnosis');
	let without_term = $state(true);
	let rows = $state<Row[]>([]);
	let editing = $state<Row | null>(null);
	let open = $state(false);
	let form = $state({ snomed_code: '', snomed_name: '' });
	let failure = $state<string | null>(null);
	let busy = $state(false);

	async function load() {
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/bpjs/snomed-terms', {
			params: { path: { facility_id }, query: { kind, without_term } }
		});
		rows = data?.items ?? [];
		failure = data ? null : errorText(error);
	}
	$effect(() => {
		void [kind, without_term];
		void load();
	});

	function start(r: Row) {
		editing = r;
		form = { snomed_code: r.snomed_code ?? '', snomed_name: r.snomed_name ?? '' };
		failure = null;
		open = true;
	}

	async function save(e: SubmitEvent) {
		e.preventDefault();
		if (!editing) return;
		busy = true;
		const { error } = await api.PUT('/api/v1/facilities/{facility_id}/bpjs/snomed-terms', {
			params: { path: { facility_id } },
			body: {
				kind,
				code: editing.code,
				snomed_code: form.snomed_code.trim() || undefined,
				snomed_name: form.snomed_name.trim() || undefined
			}
		});
		busy = false;
		failure = error ? errorText(error) : null;
		if (error) return;
		open = false;
		await load();
	}
</script>

<div class="flex flex-wrap items-end gap-3">
	<Field label="Kode" id="snomed-kind">
		<Select id="snomed-kind" bind:value={kind}>
			<option value="diagnosis">Diagnosis (ICD-10)</option>
			<option value="procedure">Tindakan (ICD-9-CM)</option>
		</Select>
	</Field>
	<label class="flex h-9 items-center gap-2 text-sm">
		<Checkbox bind:checked={without_term} /> Hanya yang belum punya istilah
	</label>
</div>
{#if !open}<FormError message={failure} />{/if}
<Card description="Kode yang dipakai setahun terakhir, yang paling sering di atas.">
	<DataTable
		columns={['Kode', 'Nama', 'Dipakai', 'SNOMED CT', '']}
		{rows}
		empty="Tidak ada kode di sini."
	>
		{#snippet row(r)}
			<Table.Cell class="px-3 py-2 font-mono text-xs">{r.code}</Table.Cell>
			<Table.Cell class="px-3 py-2">{r.display}</Table.Cell>
			<Table.Cell class="px-3 py-2 tabular-nums">{r.used}</Table.Cell>
			<Table.Cell class="px-3 py-2">
				{#if r.snomed_code}
					{r.snomed_name}
					<span class="block font-mono text-xs text-muted-foreground">{r.snomed_code}</span>
				{:else}
					<span class="text-muted-foreground">Belum ada</span>
				{/if}
			</Table.Cell>
			<Table.Cell class="px-3 py-2 text-right">
				{#if canCode}
					<Button
						size="sm"
						variant="outline"
						aria-label="Ubah istilah {r.code}"
						onclick={() => start(r)}
					>
						{t('action.edit')}
					</Button>
				{/if}
			</Table.Cell>
		{/snippet}
	</DataTable>
</Card>

<Dialog
	bind:open
	title={editing ? `Istilah untuk ${editing.code}` : 'Istilah'}
	description={editing?.display}
	error={failure}
>
	<form class="grid gap-4" onsubmit={save}>
		<Field label="Kode SNOMED CT" id="snomed-code" hint="Kosongkan untuk menghapus istilahnya.">
			<Input id="snomed-code" bind:value={form.snomed_code} inputmode="numeric" maxlength={18} />
		</Field>
		<Field label="Istilah (bahasa Inggris)" id="snomed-name">
			<Input
				id="snomed-name"
				bind:value={form.snomed_name}
				maxlength={300}
				required={!!form.snomed_code.trim()}
			/>
		</Field>
		<FormActions loading={busy} oncancel={() => (open = false)} />
	</form>
</Dialog>
