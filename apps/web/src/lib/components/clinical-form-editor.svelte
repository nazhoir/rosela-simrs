<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Fills a clinical form. The server scores every change, so what is shown
     is what will be saved. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
	import { Button, Card, Field, Input } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import { localInput, toAnswers, type Answers } from '#lib/clinical-forms.js';
	import ClinicalFormQuestions from '#lib/components/clinical-form-questions.svelte';
	import ClinicalFormResult from '#lib/components/clinical-form-result.svelte';
	import SignaturePad from '#lib/components/signature-pad.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import { session } from '#lib/session.svelte.js';

	let {
		visitId,
		definition,
		initial,
		record,
		onsaved,
		oncancel
	}: {
		visitId: string;
		definition: Schemas['FormDefinition'];
		/** First answers, as typed. */
		initial: Answers;
		/** The draft to go on with, or the signed form to correct. */
		record?: Schemas['FormRecord'];
		onsaved: (saved: Schemas['FormRecord']) => void;
		oncancel: () => void;
	} = $props();

	const facility_id = session.facilityId!;
	const correcting = $derived(record?.status === 'signed');
	// The page mounts this again for another form.
	// svelte-ignore state_referenced_locally
	let typed = $state<Answers>({ ...initial });
	/** Names and drawings of those who sign, by role. */
	// svelte-ignore state_referenced_locally
	let signed = $state(
		(definition.signers ?? []).map((s) => {
			const given = record?.signatures.find((x) => x.role === s.id);
			// A correction is signed again.
			return {
				...s,
				name: given?.name ?? '',
				drawing: record?.status === 'signed' ? '' : (given?.drawing ?? '')
			};
		})
	);
	let check = $state<Schemas['FormCheck'] | null>(null);
	let asked = $state<ReadonlySet<string>>(new Set());
	let reason = $state('');
	// svelte-ignore state_referenced_locally
	let observed = $state(localInput(record ? new Date(record.observed_at) : new Date()));
	let showOpen = $state(false);
	let failure = $state<string | null>(null);
	let busy = $state(false);
	let timer: ReturnType<typeof setTimeout> | undefined;
	let latest = 0;

	const items = $derived(definition.sections.flatMap((s) => s.items));
	const answers = $derived(toAnswers(items, typed));
	const errors = $derived<Record<string, string>>({
		...(showOpen
			? Object.fromEntries((check?.missing ?? []).map((id) => [id, 'Belum dijawab.']))
			: {}),
		...Object.fromEntries((check?.invalid ?? []).map((e) => [e.item, t(e.code)]))
	});

	async function evaluate() {
		const call = ++latest;
		const { data, error } = await api.POST(
			'/api/v1/facilities/{facility_id}/visits/{visit_id}/forms/{code}/evaluate',
			{
				params: { path: { facility_id, visit_id: visitId, code: definition.code } },
				body: { answers }
			}
		);
		// An answer changed meanwhile: a newer result is on its way.
		if (call !== latest) return;
		if (!data) {
			failure = errorText(error);
			return;
		}
		check = data;
		if (data.invalid.length === 0) asked = new Set(data.asked);
	}
	$effect(() => {
		void evaluate();
		return () => clearTimeout(timer);
	});

	function changed() {
		clearTimeout(timer);
		timer = setTimeout(evaluate, 250);
	}

	async function save(sign: boolean) {
		clearTimeout(timer);
		failure = null;
		busy = true;
		await evaluate();
		if (check?.invalid.length || (sign && check?.missing.length)) {
			busy = false;
			showOpen = true;
			failure = 'Periksa pertanyaan yang ditandai.';
			return;
		}
		// Unchanged minutes keep the exact moment.
		const before = localInput(record ? new Date(record.observed_at) : new Date());
		const observed_at =
			definition.series && observed && observed !== before
				? new Date(observed).toISOString()
				: undefined;
		const signatures = signed
			.filter((s) => s.name.trim())
			.map((s) => ({ role: s.id, name: s.name, drawing: s.drawing || undefined }));
		const path = { facility_id, form_id: record?.id ?? '' };
		const { data, error } = !record
			? await api.POST('/api/v1/facilities/{facility_id}/visits/{visit_id}/forms', {
					params: { path: { facility_id, visit_id: visitId } },
					body: { form: definition.code, answers, sign, observed_at, signatures }
				})
			: correcting
				? await api.POST('/api/v1/facilities/{facility_id}/forms/{form_id}/correct', {
						params: { path },
						body: { answers, reason, observed_at, signatures }
					})
				: await api.PUT('/api/v1/facilities/{facility_id}/forms/{form_id}', {
						params: { path },
						body: { answers, sign, observed_at, signatures }
					});
		busy = false;
		if (data) onsaved(data);
		else failure = errorText(error);
	}
</script>

<div class="flex flex-wrap items-start gap-4">
	<div class="grid min-w-0 flex-[999_1_560px] gap-4">
		<ClinicalFormQuestions
			{definition}
			bind:typed
			{asked}
			calculated={check?.answers ?? {}}
			{errors}
			onchange={changed}
		/>
		{#each signed as s, n (s.id)}
			<Card title="Tanda tangan: {s.label.toLowerCase()}" contentClass="grid gap-3">
				<Field label={s.optional ? 'Nama (opsional)' : 'Nama'} id="signer-{s.id}">
					<Input id="signer-{s.id}" class="max-w-md" bind:value={signed[n]!.name} />
				</Field>
				<SignaturePad
					bind:drawing={signed[n]!.drawing}
					label="Tanda tangan {s.label.toLowerCase()}"
				/>
			</Card>
		{/each}
	</div>
	<aside class="sticky top-20 grid min-w-64 flex-[1_1_300px] gap-4">
		<Card title="Hasil" contentClass="grid gap-4">
			<ClinicalFormResult
				result={check?.result ?? null}
				open={check?.missing.length ?? 0}
				concludes={(definition.conclusions?.length ?? 0) > 0 ||
					(definition.scores?.[0]?.bands?.length ?? 0) > 0}
			/>
			{#if definition.series}
				<Field label="Waktu pengamatan" id="form-observed">
					<Input id="form-observed" type="datetime-local" bind:value={observed} />
				</Field>
			{/if}
			{#if correcting}
				<Field label="Alasan koreksi" id="form-reason">
					<Input id="form-reason" bind:value={reason} />
				</Field>
			{/if}
			<FormError message={failure} />
			<div class="flex flex-wrap gap-2">
				<Button loading={busy} onclick={() => save(true)}>
					{correcting ? 'Simpan koreksi' : 'Tanda tangani'}
				</Button>
				{#if !correcting}
					<Button variant="outline" loading={busy} onclick={() => save(false)}>Simpan draf</Button>
				{/if}
				<Button variant="ghost" onclick={oncancel}>{t('action.cancel')}</Button>
			</div>
		</Card>
	</aside>
</div>
