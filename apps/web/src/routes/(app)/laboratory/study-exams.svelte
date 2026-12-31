<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The examinations of pathology and microbiology with their tariffs. -->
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
	import ActiveBadge from '#lib/components/active-badge.svelte';
	import FormActions from '#lib/components/form-actions.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import { given } from '#lib/forms.js';
	import { session } from '#lib/session.svelte.js';

	const path = { facility_id: session.facilityId! };
	const empty = {
		kind: 'pathology' as Schemas['StudyKind'],
		code: '',
		name: '',
		tariff_id: '',
		is_active: true
	};
	let exams = $state<Schemas['StudyExam'][]>([]);
	let tariffs = $state<Schemas['Tariff'][]>([]);
	let exam = $state({ ...empty });
	let editing = $state<string | null>(null);
	let open = $state(false);
	let failure = $state<string | null>(null);
	let busy = $state(false);

	async function load() {
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/lab/study-exams', {
			params: { path, query: { all: true } }
		});
		if (data) exams = data.items;
		else failure = errorText(error);
	}
	$effect(() => {
		void load();
		api
			.GET('/api/v1/facilities/{facility_id}/tariffs', { params: { path } })
			.then(({ data }) => (tariffs = data?.items ?? []));
	});

	function start(e?: Schemas['StudyExam']) {
		failure = null;
		editing = e?.id ?? null;
		exam = e ? { ...e, tariff_id: e.tariff_id ?? '' } : { ...empty };
		open = true;
	}

	async function save(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const body = { ...exam, tariff_id: given(exam.tariff_id) };
		const { error } = editing
			? await api.PUT('/api/v1/facilities/{facility_id}/lab/study-exams/{exam_id}', {
					params: { path: { ...path, exam_id: editing } },
					body
				})
			: await api.POST('/api/v1/facilities/{facility_id}/lab/study-exams', {
					params: { path },
					body
				});
		busy = false;
		failure = error ? errorText(error) : null;
		if (!error) {
			open = false;
			await load();
		}
	}
</script>

<div><Button onclick={() => start()}>Tambah pemeriksaan</Button></div>
<FormError message={open ? null : failure} />
<Card>
	<DataTable columns={['Kode', 'Pemeriksaan', 'Laboratorium', 'Status', '']} rows={exams}>
		{#snippet row(e)}
			<Table.Cell class="px-3 py-2 font-mono text-xs">{e.code}</Table.Cell>
			<Table.Cell class="px-3 py-2">{e.name}</Table.Cell>
			<Table.Cell class="px-3 py-2">{t(`lab.study.kind.${e.kind}`)}</Table.Cell>
			<Table.Cell class="px-3 py-2"><ActiveBadge active={e.is_active} /></Table.Cell>
			<Table.Cell class="px-3 py-2 text-right">
				<Button size="sm" variant="ghost" onclick={() => start(e)}>Ubah</Button>
			</Table.Cell>
		{/snippet}
	</DataTable>
</Card>

<Dialog
	bind:open
	title={editing ? 'Ubah pemeriksaan' : 'Tambah pemeriksaan'}
	error={failure}
	onclose={() => (failure = null)}
>
	<form class="grid gap-4" onsubmit={save} novalidate>
		<div class="grid gap-4 sm:grid-cols-2">
			<Field label="Laboratorium" id="se-kind">
				<Select id="se-kind" bind:value={exam.kind} disabled={!!editing}>
					<option value="pathology">{t('lab.study.kind.pathology')}</option>
					<option value="microbiology">{t('lab.study.kind.microbiology')}</option>
				</Select>
			</Field>
			<Field label="Kode" id="se-code">
				<Input id="se-code" bind:value={exam.code} disabled={!!editing} />
			</Field>
			<Field label="Nama" id="se-name">
				<Input id="se-name" bind:value={exam.name} placeholder="Histopatologi jaringan kecil" />
			</Field>
			<Field label="Tarif" id="se-tariff">
				<Select id="se-tariff" bind:value={exam.tariff_id}>
					<option value="">Tanpa tarif</option>
					{#each tariffs.filter((x) => x.is_active) as x (x.id)}
						<option value={x.id}>{x.name}</option>
					{/each}
				</Select>
			</Field>
		</div>
		<label class="flex items-center gap-2 text-sm">
			<Checkbox bind:checked={exam.is_active} /> Bisa diminta
		</label>
		<FormActions loading={busy} oncancel={() => (open = false)} />
	</form>
</Dialog>
