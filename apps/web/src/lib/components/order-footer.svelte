<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The end of an open laboratory or radiology order: printing what was
     released, or cancelling with a reason what was not. -->
<script lang="ts">
	import { Button, Field, Input } from '@rosela/ui';

	let {
		printLabel,
		cancellable,
		reason = $bindable(),
		oncancel
	}: {
		/** Given when there is something to print. */
		printLabel: string | undefined;
		cancellable: boolean;
		reason: string;
		oncancel: () => void;
	} = $props();
</script>

<div class="flex flex-wrap items-end gap-3 print:hidden">
	{#if printLabel}
		<Button variant="outline" onclick={() => window.print()}>{printLabel}</Button>
	{/if}
	{#if cancellable}
		<Field label="Alasan batal" id="cancel-reason">
			<Input id="cancel-reason" bind:value={reason} />
		</Field>
		<Button variant="ghost" disabled={!reason.trim()} onclick={oncancel}>
			Batalkan permintaan
		</Button>
	{/if}
</div>
