<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The shadcn-svelte input; `invalid` marks it for assistive technology and
     draws the error border. -->
<script lang="ts">
	import type { HTMLInputAttributes, HTMLInputTypeAttribute } from 'svelte/elements';
	import { Input } from './ui/input/index.js';

	let {
		ref = $bindable(null),
		value = $bindable(),
		invalid = false,
		...rest
	}: Omit<HTMLInputAttributes, 'type' | 'files'> & {
		type?: Exclude<HTMLInputTypeAttribute, 'file'>;
		ref?: HTMLInputElement | null;
		invalid?: boolean;
	} = $props();
</script>

<Input bind:ref bind:value aria-invalid={invalid || undefined} {...rest} />
