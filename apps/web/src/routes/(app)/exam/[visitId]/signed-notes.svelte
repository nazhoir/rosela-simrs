<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The signed notes of a visit. The author may correct one; the old text
     stays on record. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatDateTime, t } from '@rosela/i18n';
	import { Button, Card, Dialog, Field, Input, Select, Textarea } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import { session } from '#lib/session.svelte.js';

	let { notes, onchange }: { notes: Schemas['Note'][]; onchange: () => void } = $props();

	const facility_id = session.facilityId!;
	const canWrite = session.can('emr.note.write');
	let failure = $state<string | null>(null);
	let correcting = $state<Schemas['Note'] | null>(null);
	const prognoses: Schemas['Prognosis'][] = ['good', 'fair', 'guarded', 'poor'];
	let correction = $state({
		subjective: '',
		objective: '',
		assessment: '',
		plan: '',
		prognosis: '' as Schemas['Prognosis'] | '',
		reason: ''
	});

	function close() {
		correcting = null;
		failure = null;
	}

	function startCorrection(n: Schemas['Note']) {
		failure = null;
		correcting = n;
		correction = {
			subjective: n.subjective ?? '',
			objective: n.objective ?? '',
			assessment: n.assessment ?? '',
			plan: n.plan ?? '',
			prognosis: n.prognosis ?? '',
			reason: ''
		};
	}

	async function saveCorrection(e: SubmitEvent) {
		e.preventDefault();
		if (!correcting) return;
		const { error } = await api.POST('/api/v1/facilities/{facility_id}/notes/{note_id}/correct', {
			params: { path: { facility_id, note_id: correcting.id } },
			body: { ...correction, prognosis: correction.prognosis || undefined }
		});
		if (error) {
			failure = errorText(error);
			return;
		}
		close();
		onchange();
	}
</script>

<Card title="Catatan yang sudah ditandatangani">
	<ul class="grid gap-3 text-sm">
		{#each notes as n (n.id)}
			<li class="grid gap-1 rounded-lg border p-3 {n.replaced_by ? 'opacity-60' : ''}">
				<p class="text-xs text-muted-foreground">
					{n.author_name}{n.author_profession
						? ` · ${t(`practitioner.${n.author_profession}`)}`
						: ''}
					· {n.signed_at ? formatDateTime(n.signed_at) : ''}
				</p>
				{#if n.correction_reason}
					<p class="text-xs">Perbaikan: {n.correction_reason}</p>
				{/if}
				{#each [['S', n.subjective], ['O', n.objective], ['A', n.assessment], ['P', n.plan]] as [k, v] (k)}
					{#if v}<p class={n.replaced_by ? 'line-through' : ''}>
							<strong>{k}</strong>
							{v}
						</p>{/if}
				{/each}
				{#if n.prognosis}<p>Prognosis: {t(`prognosis.${n.prognosis}`)}</p>{/if}
				{#if n.is_mine && !n.replaced_by && canWrite}
					<Button size="sm" variant="ghost" onclick={() => startCorrection(n)}>Perbaiki</Button>
				{/if}
			</li>
		{:else}
			<li class="text-muted-foreground">Belum ada.</li>
		{/each}
	</ul>
</Card>

<Dialog
	open={!!correcting}
	title="Perbaiki catatan"
	description="Catatan lama tetap tersimpan dan ditandai sudah diperbaiki. Hanya dalam 2 x 24 jam."
	size="lg"
	error={failure}
	onclose={close}
>
	<form class="grid gap-4" onsubmit={saveCorrection}>
		{#each [['subjective', 'S'], ['objective', 'O'], ['assessment', 'A'], ['plan', 'P']] as [k, label] (k)}
			<Field {label} id="c_{k}">
				<Textarea id="c_{k}" bind:value={correction[k as 'subjective']} rows={2} />
			</Field>
		{/each}
		<Field label="Prognosis (opsional)" id="c_prognosis">
			<Select id="c_prognosis" bind:value={correction.prognosis}>
				<option value="">Belum ditulis</option>
				{#each prognoses as x (x)}<option value={x}>{t(`prognosis.${x}`)}</option>{/each}
			</Select>
		</Field>
		<Field label="Alasan perbaikan" id="c_reason">
			<Input id="c_reason" bind:value={correction.reason} required />
		</Field>
		<FormActions oncancel={close} />
	</form>
</Dialog>
