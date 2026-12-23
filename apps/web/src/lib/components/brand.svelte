<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<script lang="ts">
	let { size = 28 }: { size?: number } = $props();
</script>

<span class="inline-flex items-center gap-2 font-semibold tracking-tight">
	<img
		src="/brand/rosela-simbol-terang.svg"
		alt=""
		width={size}
		height={size}
		class="dark:hidden"
	/>
	<img
		src="/brand/rosela-simbol-gelap.svg"
		alt=""
		width={size}
		height={size}
		class="hidden dark:block"
	/>
	<span>Rosela<span class="ms-1.5 text-[0.62em] text-primary">SIMRS</span></span>
</span>
