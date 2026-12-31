<!-- SPDX-License-Identifier: MIT -->
<!-- From shadcn-svelte (https://shadcn-svelte.com), MIT licence: see NOTICE. -->
<script lang="ts">
	import { AlertDialog as AlertDialogPrimitive } from 'bits-ui';

	let { open = $bindable(false), ...restProps }: AlertDialogPrimitive.RootProps = $props();
</script>

<AlertDialogPrimitive.Root bind:open {...restProps} />
