<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<script lang="ts">
	import type { HTMLSelectAttributes } from 'svelte/elements';
	import { cn } from '../utils';

	let { class: className, value = $bindable(), children, ...rest }: HTMLSelectAttributes = $props();
</script>

<select
	class={cn(
		'flex h-11 w-full rounded-md border border-input bg-card px-3 text-sm disabled:opacity-50',
		className
	)}
	bind:value
	{...rest}
>
	{@render children?.()}
</select>
