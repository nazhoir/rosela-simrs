<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- A CODE128 barcode with its text under it. Black on white in every theme,
     so that a scanner can read it off paper and screen. -->
<script lang="ts">
	import { code128 } from '#lib/code128.js';

	let { text, class: className = '' }: { text: string; class?: string } = $props();
	const code = $derived(code128(text));
</script>

<figure class="grid justify-items-center gap-1 bg-white p-1 text-black {className}">
	<svg
		viewBox={`0 0 ${code.width} 40`}
		preserveAspectRatio="none"
		shape-rendering="crispEdges"
		role="img"
		aria-label={`Barcode ${text}`}
		class="h-14 w-full"
	>
		{#each code.bars as b (b.x)}<rect x={b.x} y="0" width={b.w} height="40" fill="black" />{/each}
	</svg>
	<figcaption class="font-mono text-xs tracking-widest">{text}</figcaption>
</figure>
