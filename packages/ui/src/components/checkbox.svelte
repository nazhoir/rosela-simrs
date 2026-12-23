<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<script lang="ts">
	import type { HTMLInputAttributes } from 'svelte/elements';
	import { cn } from '../utils';

	let { class: className, checked = $bindable(false), ...rest }: HTMLInputAttributes = $props();
</script>

<input
	type="checkbox"
	class={cn('size-4 shrink-0 accent-primary', className)}
	bind:checked
	{...rest}
/>
