<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Switches a page between its views. -->
<script lang="ts" generics="V extends string">
	import { Button } from '@rosela/ui';

	let {
		views,
		value = $bindable(),
		label
	}: {
		/** The key and the text of each view. */
		views: readonly (readonly [V, string])[];
		value: V;
		/** What the buttons choose, for screen readers. */
		label?: string;
	} = $props();
</script>

<div class="flex flex-wrap gap-1.5" role={label ? 'group' : undefined} aria-label={label}>
	{#each views as [key, text] (key)}
		<Button size="sm" variant={value === key ? 'default' : 'outline'} onclick={() => (value = key)}>
			{text}
		</Button>
	{/each}
</div>
