<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Signing with a finger, a pen or the mouse. The drawing is kept as an SVG
     path in a box of 400 by 160. -->
<script lang="ts">
	import { Button } from '@rosela/ui';

	let {
		drawing = $bindable(''),
		label
	}: {
		drawing: string;
		label: string;
	} = $props();

	let box = $state<SVGSVGElement>();
	let drawing_now = false;

	function point(e: PointerEvent): string {
		const r = box!.getBoundingClientRect();
		const x = ((e.clientX - r.left) / r.width) * 400;
		const y = ((e.clientY - r.top) / r.height) * 160;
		const within = (v: number, max: number) => Math.min(max, Math.max(0, v)).toFixed(1);
		return `${within(x, 400)} ${within(y, 160)}`;
	}
	function start(e: PointerEvent) {
		drawing_now = true;
		box!.setPointerCapture(e.pointerId);
		const p = point(e);
		// A dot is a line to the same place.
		drawing += `M${p}L${p}`;
	}
	function move(e: PointerEvent) {
		if (drawing_now && drawing.length < 39_000) drawing += `L${point(e)}`;
	}
</script>

<div class="grid gap-1.5">
	<svg
		bind:this={box}
		viewBox="0 0 400 160"
		role="img"
		aria-label={label}
		class="w-full max-w-md touch-none rounded-lg border bg-background"
		onpointerdown={start}
		onpointermove={move}
		onpointerup={() => (drawing_now = false)}
		onpointercancel={() => (drawing_now = false)}
	>
		<path
			d={drawing || undefined}
			fill="none"
			stroke="currentColor"
			stroke-width="2.5"
			stroke-linecap="round"
			stroke-linejoin="round"
		/>
	</svg>
	<div class="flex items-center gap-3 text-xs text-muted-foreground">
		<Button size="sm" variant="ghost" disabled={!drawing} onclick={() => (drawing = '')}>
			Ulangi
		</Button>
		Boleh dikosongkan bila ditandatangani di kertas.
	</div>
</div>
