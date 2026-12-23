<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<script lang="ts">
	import type { HTMLAttributes } from 'svelte/elements';
	import { cn } from '../utils';

	let {
		class: className,
		tone = 'info',
		children,
		...rest
	}: HTMLAttributes<HTMLDivElement> & { tone?: 'info' | 'danger' | 'success' } = $props();
	const tones = {
		info: 'border-border bg-muted text-foreground',
		danger: 'border-destructive/40 bg-destructive/10 text-destructive',
		success: 'border-success/40 bg-accent text-accent-foreground'
	};
</script>

<div
	role={tone === 'danger' ? 'alert' : 'status'}
	class={cn('rounded-md border px-4 py-3 text-sm', tones[tone], className)}
	{...rest}
>
	{@render children?.()}
</div>
