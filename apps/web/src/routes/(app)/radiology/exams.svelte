<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The examinations radiology offers and the link to the PACS viewer. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
	import { Button, Card, DataTable, Dialog, Field, Input, Select, Table } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import ActiveBadge from '#lib/components/active-badge.svelte';
	import FormActions from '#lib/components/form-actions.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import { given } from '#lib/forms.js';
	import { session } from '#lib/session.svelte.js';
	import { modalities } from './modalities.js';

	const facility_id = session.facilityId!;
	let open = $state(false);
	let failure = $state<string | null>(null);
	let busy = $state(false);

	function close() {
		open = false;
		failure = null;
	}

	let exams = $state<Schemas['RadiologyExam'][]>([]);
	let tariffs = $state<Schemas['Tariff'][]>([]);
	let viewerUrl = $state('');
	const emptyExam = {
		code: '',
		name: '',
		modality: 'DX' as Schemas['Modality'],
		body_part: '',
		loinc_code: '',
		tariff_id: ''
	};
	let exam = $state({ ...emptyExam });
	let examEdit = $state<string | null>(null);
	async function loadExams() {
		const [e, tf, s] = await Promise.all([
			api.GET('/api/v1/facilities/{facility_id}/radiology/exams', {
				params: { path: { facility_id }, query: { all: true } }
			}),
			api.GET('/api/v1/facilities/{facility_id}/tariffs', { params: { path: { facility_id } } }),
			api.GET('/api/v1/facilities/{facility_id}/radiology/settings', {
				params: { path: { facility_id } }
			})
		]);
		exams = e.data?.items ?? [];
		tariffs = tf.data?.items ?? [];
		viewerUrl = s.data?.viewer_url ?? '';
	}
	$effect(() => {
		void loadExams();
	});
	function startExam(x?: Schemas['RadiologyExam']) {
		failure = null;
		examEdit = x?.id ?? null;
		exam = x
			? {
					code: x.code,
					name: x.name,
					modality: x.modality,
					body_part: x.body_part ?? '',
					loinc_code: x.loinc_code ?? '',
					tariff_id: x.tariff_id ?? ''
				}
			: { ...emptyExam };
		open = true;
	}
	async function saveExam(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const existing = exams.find((x) => x.id === examEdit);
		const body = {
			...exam,
			body_part: given(exam.body_part),
			loinc_code: given(exam.loinc_code),
			tariff_id: given(exam.tariff_id),
			is_active: existing?.is_active ?? true
		};
		const { error } = examEdit
			? await api.PUT('/api/v1/facilities/{facility_id}/radiology/exams/{exam_id}', {
					params: { path: { facility_id, exam_id: examEdit } },
					body
				})
			: await api.POST('/api/v1/facilities/{facility_id}/radiology/exams', {
					params: { path: { facility_id } },
					body
				});
		busy = false;
		if (error) failure = errorText(error);
		else {
			close();
			await loadExams();
		}
	}
	async function saveViewer(e: SubmitEvent) {
		e.preventDefault();
		const { error } = await api.PUT('/api/v1/facilities/{facility_id}/radiology/settings', {
			params: { path: { facility_id } },
			body: { viewer_url: viewerUrl.trim() || null }
		});
		failure = error ? errorText(error) : null;
	}
</script>

<FormError message={open ? null : failure} />

<Card
	title="Penampil PACS"
	description="Alamat penampil gambar dengan {'{accession}'} atau {'{study_uid}'}, misalnya http://pacs.rs.local/viewer?accession={'{accession}'}"
>
	<form class="flex flex-wrap items-end gap-3" onsubmit={saveViewer} novalidate>
		<Field label="Alamat penampil" id="viewer">
			<Input id="viewer" bind:value={viewerUrl} class="min-w-96" />
		</Field>
		<Button type="submit">{t('action.save')}</Button>
	</form>
</Card>
<div><Button onclick={() => startExam()}>Tambah pemeriksaan</Button></div>
<Card>
	<DataTable
		columns={['Kode', 'Pemeriksaan', 'Modalitas', 'Bagian tubuh', 'Status', '']}
		rows={exams}
	>
		{#snippet row(x)}
			<Table.Cell class="px-3 py-2 font-mono text-xs">{x.code}</Table.Cell>
			<Table.Cell class="px-3 py-2">{x.name}</Table.Cell>
			<Table.Cell class="px-3 py-2">{t(`modality.${x.modality}`)}</Table.Cell>
			<Table.Cell class="px-3 py-2">{x.body_part ?? '-'}</Table.Cell>
			<Table.Cell class="px-3 py-2">
				<ActiveBadge active={x.is_active} />
			</Table.Cell>
			<Table.Cell class="px-3 py-2 text-right">
				<Button size="sm" variant="ghost" onclick={() => startExam(x)}>Ubah</Button>
			</Table.Cell>
		{/snippet}
	</DataTable>
</Card>

<Dialog
	{open}
	title={examEdit ? 'Ubah pemeriksaan' : 'Tambah pemeriksaan'}
	error={failure}
	onclose={close}
>
	<form class="grid gap-4" onsubmit={saveExam} novalidate>
		<div class="grid gap-4 sm:grid-cols-2">
			<Field label="Kode" id="e-code">
				<Input id="e-code" bind:value={exam.code} disabled={!!examEdit} />
			</Field>
			<Field label="Nama" id="e-name"><Input id="e-name" bind:value={exam.name} /></Field>
			<Field label="Modalitas" id="e-modality">
				<Select id="e-modality" bind:value={exam.modality}>
					{#each modalities as m (m)}<option value={m}>{t(`modality.${m}`)}</option>{/each}
				</Select>
			</Field>
			<Field label="Bagian tubuh" id="e-body">
				<Input id="e-body" bind:value={exam.body_part} />
			</Field>
			<Field label="Kode LOINC" id="e-loinc">
				<Input id="e-loinc" bind:value={exam.loinc_code} />
			</Field>
			<Field label="Tarif" id="e-tariff">
				<Select id="e-tariff" bind:value={exam.tariff_id}>
					<option value="">Tanpa tarif</option>
					{#each tariffs.filter((x) => x.is_active) as x (x.id)}
						<option value={x.id}>{x.name}</option>
					{/each}
				</Select>
			</Field>
		</div>
		<FormActions
			label={examEdit ? t('action.save') : t('action.add')}
			loading={busy}
			oncancel={close}
		/>
	</form>
</Dialog>
