<!-- SPDX-License-Identifier: MIT -->
<!-- From shadcn-svelte (https://shadcn-svelte.com), MIT licence: see NOTICE. -->
<script lang="ts">
	import { Tooltip as TooltipPrimitive } from 'bits-ui';

	let { delayDuration = 0, ...restProps }: TooltipPrimitive.ProviderProps = $props();
</script>

<TooltipPrimitive.Provider {delayDuration} {...restProps} />
