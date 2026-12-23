<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Queue call display for the waiting room. Shows queue numbers and
     initials only, never full names or diagnoses. A call is announced out
     loud; when the network drops, the last numbers stay on screen. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { onMount } from 'svelte';
	import { callText, speak } from '#lib/announce.js';
	import { call, follow } from '#lib/api.js';
	import { clock } from '#lib/clock.svelte.js';
	import { device } from '#lib/device.svelte.js';

	type Called = { unit_id: string; unit_name: string; queue_code: string; initials: string };
	const time = clock();
	let board = $state<Schemas['BoardUnit'][]>([]);
	let latest = $state<Called | null>(null);
	let online = $state(false);
	let soundOn = $state(false);
	let flash = $state(false);

	async function load() {
		const r = await call<{ items: Schemas['BoardUnit'][] }>('/api/v1/devices/display/board');
		if (r.data) board = r.data.items;
	}

	onMount(() => {
		void load();
		let timer: ReturnType<typeof setTimeout> | undefined;
		const stop = follow(
			'/api/v1/devices/display/events',
			(name, data) => {
				if (name === 'queue.called') {
					latest = data as Called;
					flash = true;
					clearTimeout(timer);
					timer = setTimeout(() => (flash = false), 8_000);
					if (soundOn) speak(callText(latest.queue_code, latest.unit_name));
				}
				if (name === 'queue.changed' || name === 'queue.called') void load();
			},
			(isOnline) => {
				online = isOnline;
				if (isOnline) void load();
			}
		);
		return () => {
			stop();
			clearTimeout(timer);
		};
	});
</script>

<main
	class="grid min-h-dvh grid-rows-[auto_auto_1fr_auto] gap-8 bg-foreground p-10 text-background"
>
	<header class="flex items-center justify-between text-2xl">
		<span class="font-semibold">{device.me?.facility_name}</span>
		<span class="flex items-center gap-6 opacity-80">
			{#if !soundOn}
				<!-- Browsers only allow sound after a touch or click on the page. -->
				<button
					type="button"
					class="rounded-lg border border-background/40 px-4 py-2 text-lg"
					onclick={() => {
						soundOn = true;
						speak('Suara panggilan aktif');
					}}
				>
					Aktifkan suara
				</button>
			{/if}
			{#if !online}<span class="text-lg text-amber-300">
					Terputus, menampilkan data terakhir
				</span>{/if}
			<span>{time.text}</span>
		</span>
	</header>

	<section
		class="grid place-content-center rounded-3xl p-8 text-center transition-colors {flash
			? 'bg-primary text-primary-foreground'
			: 'bg-background/5'}"
		aria-live="assertive"
	>
		{#if latest}
			<p class="text-4xl opacity-90">Nomor antrean</p>
			<p class="font-heading text-[11rem] leading-none font-extrabold tabular-nums">
				{latest.queue_code}
			</p>
			<p class="text-4xl font-semibold">{latest.initials} · silakan ke {latest.unit_name}</p>
		{:else}
			<p class="text-4xl opacity-80">Menunggu panggilan pertama</p>
		{/if}
	</section>

	<section class="grid content-start gap-5 sm:grid-cols-2 xl:grid-cols-3">
		{#each board as u (u.unit_id)}
			<div class="grid gap-3 rounded-2xl bg-background/10 p-6">
				<h2 class="text-3xl font-bold">{u.unit_name}</h2>
				<p class="text-xl opacity-80">Dipanggil</p>
				<p class="font-heading text-6xl font-extrabold tabular-nums">
					{u.calling?.queue_code ?? '---'}
				</p>
				<p class="text-xl opacity-80">
					Berikutnya: {u.next.map((n) => n.queue_code).join(', ') || '-'}
				</p>
				<p class="text-lg opacity-60">{u.waiting} menunggu</p>
			</div>
		{/each}
	</section>

	<footer class="text-center opacity-60">Rosela-SIMRS</footer>
</main>
