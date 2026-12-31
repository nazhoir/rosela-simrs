<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The shadcn-svelte native select, full width by default. Its options are
     plain <option> elements, so the keyboard and the barcode scanner work as
     in any form. -->
<script lang="ts">
	import type { ComponentProps } from 'svelte';
	import { cn } from '../utils';
	import { NativeSelect } from './ui/native-select/index.js';

	let {
		ref = $bindable(null),
		value = $bindable(),
		class: className,
		...rest
	}: ComponentProps<typeof NativeSelect> = $props();
</script>

<NativeSelect bind:ref bind:value class={cn('w-full', className)} {...rest} />
