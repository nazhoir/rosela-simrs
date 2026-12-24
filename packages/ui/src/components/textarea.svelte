<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<script lang="ts">
	import type { HTMLTextareaAttributes } from 'svelte/elements';
	import { cn } from '../utils';

	let {
		class: className,
		value = $bindable(),
		invalid = false,
		...rest
	}: HTMLTextareaAttributes & { invalid?: boolean } = $props();
</script>

<textarea
	class={cn(
		'flex min-h-24 w-full rounded-md border border-input bg-card px-3 py-2 text-sm placeholder:text-muted-foreground disabled:opacity-50 aria-[invalid=true]:border-destructive',
		className
	)}
	aria-invalid={invalid}
	bind:value
	{...rest}></textarea>
