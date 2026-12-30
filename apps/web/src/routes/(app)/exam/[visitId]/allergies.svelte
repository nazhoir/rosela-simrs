<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The allergies of the patient. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText } from '@rosela/i18n';
	import { Button, Card, Dialog, Field, Input } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import { session } from '#lib/session.svelte.js';

	let { rec, onchange }: { rec: Schemas['ClinicalRecord']; onchange: () => void } = $props();

	const facility_id = session.facilityId!;
	const canAdd = session.can('emr.allergy.write');
	let failure = $state<string | null>(null);
	let busy = $state(false);
	let open = $state(false);
	let allergy = $state({ substance: '', reaction: '' });

	function close() {
		open = false;
		failure = null;
	}

	function openAllergy() {
		failure = null;
		allergy = { substance: '', reaction: '' };
		open = true;
	}

	async function addAllergy(e: SubmitEvent) {
		e.preventDefault();
		failure = null;
		busy = true;
		const { error } = await api.POST(
			'/api/v1/facilities/{facility_id}/patients/{patient_id}/allergies',
			{
				params: { path: { facility_id, patient_id: rec.patient.id } },
				body: { substance: allergy.substance, reaction: allergy.reaction || undefined }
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
</script>

<Card title="Alergi">
	<ul class="grid gap-1 text-sm">
		{#each rec.allergies as a (a.id)}
			<li>
				<span class="font-semibold">{a.substance}</span>
				{#if a.reaction}<span class="text-muted-foreground">· {a.reaction}</span>{/if}
			</li>
		{:else}
			<li class="text-muted-foreground">Tidak ada alergi tercatat.</li>
		{/each}
	</ul>
	{#if canAdd}
		<div>
			<Button size="sm" variant="outline" onclick={openAllergy}>Tambah alergi</Button>
		</div>
	{/if}
</Card>

<Dialog {open} title="Tambah alergi" size="sm" error={failure} onclose={close}>
	<form class="grid gap-4" onsubmit={addAllergy}>
		<Field label="Zat atau obat" id="allergy_substance">
			<Input id="allergy_substance" bind:value={allergy.substance} />
		</Field>
		<Field label="Reaksi" id="allergy_reaction">
			<Input id="allergy_reaction" bind:value={allergy.reaction} placeholder="Misalnya ruam" />
		</Field>
		<FormActions
			label="Tambah alergi"
			loading={busy}
			disabled={!allergy.substance.trim()}
			oncancel={close}
		/>
	</form>
</Dialog>
