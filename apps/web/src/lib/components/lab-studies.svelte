<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Pathology and microbiology on the examination page: send a specimen for
     this visit and read the released report. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
	import {
		Badge,
		Button,
		Card,
		Collapsible,
		Dialog,
		Field,
		Input,
		Select,
		Textarea
	} from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import StudyReport from '#lib/components/study-report.svelte';
	import { given } from '#lib/forms.js';
	import { session } from '#lib/session.svelte.js';

	let { visitId, open }: { visitId: string; open: boolean } = $props();
	const facility_id = session.facilityId!;
	const canOrder = session.can('lab.order.create');
	const empty = {
		exam_id: '',
		priority: 'routine' as Schemas['Priority'],
		clinical_note: '',
		specimen: '',
		site: '',
		method: '',
		preparation: ''
	};
	let exams = $state<Schemas['StudyExam'][]>([]);
	let studies = $state<Schemas['Study'][]>([]);
	let draft = $state({ ...empty });
	let ordering = $state(false);
	let failure = $state<string | null>(null);
	let busy = $state(false);

	const exam = $derived(exams.find((e) => e.id === draft.exam_id));

	async function load() {
		const { data, error } = await api.GET(
			'/api/v1/facilities/{facility_id}/visits/{visit_id}/lab-studies',
			{ params: { path: { facility_id, visit_id: visitId } } }
		);
		if (data) studies = data.items;
		else failure = errorText(error);
	}
	$effect(() => {
		void visitId;
		void load();
		if (canOrder)
			api
				.GET('/api/v1/facilities/{facility_id}/lab/study-exams', {
					params: { path: { facility_id } }
				})
				.then(({ data }) => (exams = data?.items ?? []));
	});

	function start() {
		failure = null;
		draft = { ...empty };
		ordering = true;
	}

	async function order(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const { error } = await api.POST(
			'/api/v1/facilities/{facility_id}/visits/{visit_id}/lab-studies',
			{
				params: { path: { facility_id, visit_id: visitId } },
				body: {
					exam_id: draft.exam_id,
					priority: draft.priority,
					clinical_note: given(draft.clinical_note),
					specimen: draft.specimen,
					site: given(draft.site),
					method: given(draft.method),
					preparation: given(draft.preparation)
				}
			}
		);
		busy = false;
		if (error) failure = errorText(error);
		else {
			failure = null;
			ordering = false;
			await load();
		}
	}
</script>

{#if studies.length > 0 || (canOrder && open && exams.length > 0)}
	<Card title="Patologi anatomi dan mikrobiologi">
		<FormError message={ordering ? null : failure} />
		{#if canOrder && open && exams.length > 0}
			<Button class="mb-4" size="sm" variant="outline" onclick={start}>Kirim spesimen</Button>
		{/if}
		<ul class="grid gap-3 text-sm">
			{#each studies as s (s.id)}
				<li class="grid gap-1.5 rounded-lg border p-3">
					<p class="flex flex-wrap items-center justify-between gap-2">
						<span class="font-medium">{s.exam_name}</span>
						<Badge tone={s.status === 'reported' ? 'success' : 'neutral'}>
							{t(`lab.study.status.${s.status}`)}
						</Badge>
					</p>
					<p class="text-xs text-muted-foreground">
						<span class="font-mono">{s.number}</span> · {s.specimen}{s.site ? `, ${s.site}` : ''}
					</p>
					{#if s.report}
						{#if s.report.conclusion}<p>{s.report.conclusion}</p>{/if}
						<Collapsible.Root>
							<Collapsible.Trigger class="text-xs font-semibold text-primary underline">
								Baca hasil lengkap
							</Collapsible.Trigger>
							<Collapsible.Content class="pt-2">
								<StudyReport report={s.report} />
							</Collapsible.Content>
						</Collapsible.Root>
					{/if}
				</li>
			{:else}
				<li class="text-muted-foreground">Belum ada spesimen yang dikirim.</li>
			{/each}
		</ul>
	</Card>
{/if}

<Dialog
	bind:open={ordering}
	title="Kirim spesimen"
	size="lg"
	error={failure}
	onclose={() => (failure = null)}
>
	<form class="grid gap-4" onsubmit={order}>
		<div class="grid gap-4 sm:grid-cols-2">
			<Field label="Pemeriksaan" id="study-exam">
				<Select id="study-exam" bind:value={draft.exam_id} required>
					<option value="">Pilih</option>
					{#each ['pathology', 'microbiology'] as kind (kind)}
						<optgroup label={t(`lab.study.kind.${kind}`)}>
							{#each exams.filter((e) => e.kind === kind) as e (e.id)}
								<option value={e.id}>{e.name}</option>
							{/each}
						</optgroup>
					{/each}
				</Select>
			</Field>
			<Field label="Prioritas" id="study-priority">
				<Select id="study-priority" bind:value={draft.priority}>
					<option value="routine">{t('lab.priority.routine')}</option>
					<option value="urgent">{t('lab.priority.urgent')}</option>
				</Select>
			</Field>
			<Field label="Spesimen" id="study-specimen">
				<Input
					id="study-specimen"
					bind:value={draft.specimen}
					placeholder={exam?.kind === 'microbiology' ? 'Darah, urine, pus' : 'Jaringan payudara'}
					required
				/>
			</Field>
			<Field label="Lokasi pengambilan (opsional)" id="study-site">
				<Input id="study-site" bind:value={draft.site} />
			</Field>
			<Field label="Cara pengambilan (opsional)" id="study-method">
				<Input
					id="study-method"
					bind:value={draft.method}
					placeholder={exam?.kind === 'microbiology' ? 'Aspirasi, usap' : 'Eksisi, FNAB'}
				/>
			</Field>
			<Field
				label={exam?.kind === 'microbiology'
					? 'Antibiotik sebelum pengambilan (opsional)'
					: 'Cairan fiksasi (opsional)'}
				id="study-preparation"
			>
				<Input id="study-preparation" bind:value={draft.preparation} />
			</Field>
		</div>
		<Field label="Informasi klinis (opsional)" id="study-note">
			<Textarea id="study-note" bind:value={draft.clinical_note} rows={3} />
		</Field>
		<FormActions label="Kirim permintaan" loading={busy} oncancel={() => (ordering = false)} />
	</form>
</Dialog>
