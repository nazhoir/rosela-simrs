<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<script lang="ts">
	let { size = 28 }: { size?: number } = $props();
</script>

<span class="inline-flex items-center gap-2.5 tracking-tight">
	<img src="/brand/rosela-symbol-light.svg" alt="" width={size} height={size} class="dark:hidden" />
	<img
		src="/brand/rosela-symbol-dark.svg"
		alt=""
		width={size}
		height={size}
		class="hidden dark:block"
	/>
	<span class="font-heading text-[19px] font-extrabold">
		Rosela<span class="ms-1.5 text-xs font-semibold text-primary">SIMRS</span>
	</span>
</span>
