<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The shadcn-svelte badge in the tones of the app. -->
<script lang="ts">
	import type { HTMLAttributes } from 'svelte/elements';
	import { cn } from '../utils';
	import { Badge, type BadgeVariant } from './ui/badge/index.js';

	type Tone = 'neutral' | 'primary' | 'success' | 'danger';
	let {
		class: className,
		tone = 'neutral',
		children,
		...rest
	}: HTMLAttributes<HTMLSpanElement> & { tone?: Tone } = $props();
	const variants: Record<Tone, BadgeVariant> = {
		neutral: 'outline',
		primary: 'secondary',
		success: 'outline',
		danger: 'destructive'
	};
	const tones: Record<Tone, string> = {
		neutral: 'border-transparent bg-muted text-muted-foreground',
		primary: '',
		success: 'border-transparent bg-success-soft text-success-soft-foreground',
		danger: ''
	};
</script>

<Badge variant={variants[tone]} class={cn(tones[tone], className)} {...rest}>
	{@render children?.()}
</Badge>
