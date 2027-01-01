<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Takes back a referral at Sisrute, or answers one that came in. Sisrute
     wants to know which officer does it. -->
<script lang="ts">
	import { Dialog, Field, Input, Select, Textarea } from '@rosela/ui';
	import FormActions from '#lib/components/form-actions.svelte';
	import { session } from '#lib/session.svelte.js';

	export interface Officer {
		officer_name: string;
		officer_nik: string;
		accepted: boolean;
		note: string;
	}
	let {
		title,
		description,
		label,
		answers = false,
		act,
		onclose
	}: {
		title: string;
		description: string;
		label: string;
		/** Also asks whether the patient can come, and why not. */
		answers?: boolean;
		/** Returns the text of an error, or nothing when it worked. */
		act: (o: Officer) => Promise<string | null>;
		onclose: () => void;
	} = $props();
	let form = $state({ officer_name: session.me?.display_name ?? '', officer_nik: '', note: '' });
	let accepted = $state('yes');
	let failure = $state<string | null>(null);
	let busy = $state(false);

	async function submit(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		failure = await act({ ...form, accepted: accepted === 'yes' });
		busy = false;
		if (!failure) onclose();
	}
</script>

<Dialog open {title} {description} error={failure} {onclose}>
	<form class="grid gap-3" onsubmit={submit}>
		{#if answers}
			<Field label="Jawaban" id="officer-answer">
				<Select id="officer-answer" bind:value={accepted}>
					<option value="yes">Diterima</option>
					<option value="no">Tidak diterima</option>
				</Select>
			</Field>
			<Field
				label={accepted === 'yes' ? 'Keterangan (opsional)' : 'Alasan tidak diterima'}
				id="officer-note"
			>
				<Textarea id="officer-note" rows={2} bind:value={form.note} />
			</Field>
		{/if}
		<div class="grid gap-3 sm:grid-cols-2">
			<Field label="Petugas" id="officer-name">
				<Input id="officer-name" bind:value={form.officer_name} />
			</Field>
			<Field label="NIK petugas" id="officer-nik">
				<Input id="officer-nik" inputmode="numeric" bind:value={form.officer_nik} />
			</Field>
		</div>
		<FormActions {label} loading={busy} oncancel={onclose} />
	</form>
</Dialog>
