<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Buttons that filter a worklist by status, each with its count. -->
<script lang="ts" generics="S extends string">
	import { Button } from '@rosela/ui';

	let {
		filters,
		counts,
		value = $bindable(),
		class: className = ''
	}: {
		filters: readonly (readonly [S, string])[];
		counts: Record<string, number>;
		value: S;
		class?: string;
	} = $props();
</script>

<div class="flex flex-wrap gap-1.5 {className}" role="group" aria-label="Saring status">
	{#each filters as [key, label] (key)}
		<Button size="sm" variant={value === key ? 'default' : 'outline'} onclick={() => (value = key)}>
			{label} <span class="tabular-nums opacity-70">{counts[key]}</span>
		</Button>
	{/each}
</div>
