<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The shadcn-svelte alert in the three tones of the app. -->
<script lang="ts">
	import type { HTMLAttributes } from 'svelte/elements';
	import { cn } from '../utils';
	import { Alert } from './ui/alert/index.js';

	let {
		class: className,
		tone = 'info',
		children,
		...rest
	}: HTMLAttributes<HTMLDivElement> & { tone?: 'info' | 'danger' | 'success' } = $props();
	const tones = {
		info: 'bg-muted',
		danger: 'border-destructive/40 bg-destructive/10',
		success: 'border-success/40 bg-success-soft text-success-soft-foreground'
	};
</script>

<Alert
	variant={tone === 'danger' ? 'destructive' : 'default'}
	role={tone === 'danger' ? 'alert' : 'status'}
	class={cn('px-4 py-3', tones[tone], className)}
	{...rest}
>
	<div>{@render children?.()}</div>
</Alert>
