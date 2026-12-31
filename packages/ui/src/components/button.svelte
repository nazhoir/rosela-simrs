<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The shadcn-svelte button with a busy state: while `loading`, it shows a
     spinner and takes no clicks. -->
<script lang="ts">
	import { Button, type ButtonProps } from './ui/button/index.js';
	import { Spinner } from './ui/spinner/index.js';

	let {
		ref = $bindable(null),
		disabled = false,
		loading = false,
		children,
		...rest
	}: ButtonProps & { loading?: boolean } = $props();
</script>

<Button bind:ref disabled={disabled || loading} aria-busy={loading || undefined} {...rest}>
	{#if loading}<Spinner data-icon="inline-start" />{/if}
	{@render children?.()}
</Button>
