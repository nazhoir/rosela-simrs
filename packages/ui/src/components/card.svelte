<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<script lang="ts">
	import type { Snippet } from 'svelte';
	import type { HTMLAttributes } from 'svelte/elements';
	import { cn } from '../utils';

	let {
		class: className,
		title,
		description,
		actions,
		children,
		...rest
	}: HTMLAttributes<HTMLElement> & {
		title?: string;
		description?: string;
		actions?: Snippet;
	} = $props();
</script>

<section
	class={cn('rounded-lg border bg-card text-card-foreground shadow-xs', className)}
	{...rest}
>
	{#if title || actions}
		<header class="flex flex-wrap items-start justify-between gap-3 border-b px-5 py-4">
			<div class="grid gap-1">
				{#if title}<h2 class="text-base font-semibold">{title}</h2>{/if}
				{#if description}<p class="text-sm text-muted-foreground">{description}</p>{/if}
			</div>
			{@render actions?.()}
		</header>
	{/if}
	<div class="px-5 py-4">{@render children?.()}</div>
</section>
