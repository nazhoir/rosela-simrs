<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Asks why something is cancelled or removed, then does it. `act` returns
     the text of an error, or nothing when it worked. -->
<script lang="ts">
	import { Dialog, Field, Textarea } from '@rosela/ui';
	import FormActions from '#lib/components/form-actions.svelte';

	let {
		title,
		description,
		label,
		act,
		onclose
	}: {
		title: string;
		description?: string;
		/** On the button, such as "Batalkan janji temu". */
		label: string;
		act: (reason: string) => Promise<string | null>;
		onclose: () => void;
	} = $props();

	let reason = $state('');
	let failure = $state<string | null>(null);
	let busy = $state(false);

	async function submit(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		failure = await act(reason);
		busy = false;
		if (!failure) onclose();
	}
</script>

<Dialog open {title} {description} error={failure} {onclose}>
	<form class="grid gap-4" onsubmit={submit}>
		<Field label="Alasan" id="reason">
			<Textarea id="reason" rows={2} maxlength={500} bind:value={reason} />
		</Field>
		<FormActions {label} loading={busy} disabled={!reason.trim()} oncancel={onclose} />
	</form>
</Dialog>
