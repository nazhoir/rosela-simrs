<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- A label, a control and an optional hint or error message. -->
<script lang="ts">
	import type { Snippet } from 'svelte';
	import Label from './label.svelte';

	let {
		label,
		id,
		hint,
		error,
		children
	}: { label: string; id: string; hint?: string; error?: string; children: Snippet } = $props();
</script>

<div class="grid content-start gap-1.5">
	<Label for={id}>{label}</Label>
	{@render children()}
	{#if error}
		<p class="text-sm text-destructive" id="{id}-error">{error}</p>
	{:else if hint}
		<p class="text-sm text-muted-foreground">{hint}</p>
	{/if}
</div>
