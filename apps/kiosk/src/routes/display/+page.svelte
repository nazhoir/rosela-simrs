<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Queue call display. Shows queue numbers and initials only, never full names
     or diagnoses. Live updates over SSE arrive with the queue module in phase 1. -->
<script lang="ts">
	import { clock } from '#lib/clock.svelte.js';
	import { device } from '#lib/device.svelte.js';

	const time = clock();
</script>

<main class="grid min-h-dvh grid-rows-[auto_1fr_auto] bg-foreground p-10 text-background">
	<header class="flex items-center justify-between text-2xl">
		<span class="font-semibold">Layar panggil</span>
		<span class="opacity-80">{time.text}</span>
	</header>
	<section class="grid place-content-center text-center">
		<p class="text-3xl opacity-80">Nomor antrean</p>
		<p class="text-[10rem] leading-none font-bold tabular-nums">---</p>
		<p class="text-2xl opacity-80">Belum terhubung ke antrean</p>
	</section>
	<footer class="text-center opacity-60">{device.me?.facility_name} · Rosela-SIMRS</footer>
</main>
