<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<script lang="ts">
	import type { HTMLInputAttributes } from 'svelte/elements';
	import { cn } from '../utils';

	let {
		class: className,
		value = $bindable(),
		invalid = false,
		...rest
	}: HTMLInputAttributes & { invalid?: boolean } = $props();
</script>

<input
	class={cn(
		'flex h-11 w-full rounded-md border border-input bg-card px-3 text-sm placeholder:text-muted-foreground disabled:opacity-50 aria-[invalid=true]:border-destructive',
		className
	)}
	aria-invalid={invalid}
	bind:value
	{...rest}
/>
