<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- A shadcn-svelte field: a label, a control and an optional hint or error
     message. -->
<script lang="ts">
	import type { Snippet } from 'svelte';
	import * as Field from './ui/field/index.js';

	let {
		label,
		id,
		hint,
		error,
		children
	}: { label: string; id: string; hint?: string; error?: string; children: Snippet } = $props();
</script>

<Field.Field class="content-start gap-1.5" data-invalid={error ? true : undefined}>
	<Field.Label for={id}>{label}</Field.Label>
	{@render children()}
	{#if error}
		<Field.Error id="{id}-error">{error}</Field.Error>
	{:else if hint}
		<Field.Description>{hint}</Field.Description>
	{/if}
</Field.Field>
