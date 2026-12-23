<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<script lang="ts">
	import type { HTMLAttributes } from 'svelte/elements';
	import { tv, type VariantProps } from 'tailwind-variants';
	import { cn } from '../utils';

	const badge = tv({
		base: 'inline-flex items-center rounded-full px-2 py-0.5 text-xs font-medium',
		variants: {
			tone: {
				neutral: 'bg-muted text-muted-foreground',
				primary: 'bg-secondary text-secondary-foreground',
				success: 'bg-accent text-accent-foreground',
				danger: 'bg-destructive/10 text-destructive'
			}
		},
		defaultVariants: { tone: 'neutral' }
	});

	let {
		class: className,
		tone = 'neutral',
		children,
		...rest
	}: HTMLAttributes<HTMLSpanElement> & { tone?: VariantProps<typeof badge>['tone'] } = $props();
</script>

<span class={cn(badge({ tone }), className)} {...rest}>{@render children?.()}</span>
