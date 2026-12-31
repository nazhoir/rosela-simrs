<!-- SPDX-License-Identifier: MIT -->
<!-- From shadcn-svelte (https://shadcn-svelte.com), MIT licence: see NOTICE. -->
<script lang="ts">
	import { DropdownMenu as DropdownMenuPrimitive } from 'bits-ui';

	let { open = $bindable(false), ...restProps }: DropdownMenuPrimitive.RootProps = $props();
</script>

<DropdownMenuPrimitive.Root bind:open {...restProps} />
