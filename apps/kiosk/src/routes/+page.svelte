<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- APM (anjungan pendaftaran mandiri). The flows arrive in phase 1. -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { clock } from '#lib/clock.svelte.js';

	const time = clock();
</script>

<main class="flex min-h-dvh flex-col bg-background p-8">
	<header class="flex items-center justify-between">
		<span class="flex items-center gap-3 text-2xl font-semibold">
			<img src="/favicon.svg" alt="" width="40" height="40" />Rosela-SIMRS
		</span>
		<span class="text-xl text-muted-foreground">{time.text}</span>
	</header>
	<section class="grid flex-1 place-content-center gap-8 text-center">
		<h1 class="text-4xl font-semibold">Selamat datang</h1>
		<p class="text-xl text-muted-foreground">
			Anjungan pendaftaran mandiri belum aktif. Silakan ke loket pendaftaran.
		</p>
		<div class="grid gap-4 sm:grid-cols-2">
			<div class="rounded-lg border bg-card p-8 text-2xl opacity-60">Pasien lama</div>
			<div class="rounded-lg border bg-card p-8 text-2xl opacity-60">Ambil nomor antrean</div>
		</div>
	</section>
	<footer class="text-center text-sm text-muted-foreground">
		<a href={resolve('/display')}>Layar panggil</a>
	</footer>
</main>
