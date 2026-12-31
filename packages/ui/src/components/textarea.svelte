<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The shadcn-svelte textarea; `invalid` as on the input. -->
<script lang="ts">
	import type { ComponentProps } from 'svelte';
	import { Textarea } from './ui/textarea/index.js';

	let {
		ref = $bindable(null),
		value = $bindable(),
		invalid = false,
		...rest
	}: ComponentProps<typeof Textarea> & { invalid?: boolean } = $props();
</script>

<Textarea bind:ref bind:value aria-invalid={invalid || undefined} {...rest} />
