<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The shadcn-svelte card with an optional title, description and actions. -->
<script lang="ts">
	import type { Snippet } from 'svelte';
	import type { HTMLAttributes } from 'svelte/elements';
	import * as Card from './ui/card/index.js';

	let {
		class: className,
		contentClass,
		title,
		description,
		actions,
		children,
		...rest
	}: HTMLAttributes<HTMLDivElement> & {
		/** Layout of the body, for example `grid gap-3`. */
		contentClass?: string;
		title?: string;
		description?: string;
		actions?: Snippet;
	} = $props();
</script>

<Card.Root class={className} {...rest}>
	{#if title || description || actions}
		<Card.Header class="border-b">
			{#if title}<Card.Title><h2 class="text-base font-semibold">{title}</h2></Card.Title>{/if}
			{#if description}<Card.Description>{description}</Card.Description>{/if}
			{#if actions}
				<Card.Action class="flex flex-wrap items-center gap-2">{@render actions()}</Card.Action>
			{/if}
		</Card.Header>
	{/if}
	<Card.Content class={contentClass}>{@render children?.()}</Card.Content>
</Card.Root>
