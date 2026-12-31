<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Queue call display for the waiting room. Shows queue numbers and
     initials only, never full names or diagnoses. A call is announced out
     loud from the voice pack (@rosela/voice); when the network drops, the
     last numbers stay on screen.

     An admin chooses the units the display serves and its mode (Perangkat):
     screen and voice, screen only, or voice only. In voice only mode the
     screen stays dark and the board is never loaded: the device only
     follows the calls and says them. -->
<script lang="ts">
	import { Button } from '@rosela/ui';
	import type { Schemas } from '@rosela/api-client';
	import { t } from '@rosela/i18n';
	import { onMount } from 'svelte';
	import { call, follow } from '#lib/api.js';
	import { clock } from '#lib/clock.svelte.js';
	import { device } from '#lib/device.svelte.js';
	import { createAnnouncer } from '@rosela/voice';

	type Called = {
		unit_id: string;
		unit_name: string;
		queue_code: string;
		initials: string;
		/** `workstation`: the unit's staff computers say the call, not displays. */
		call_voice?: string;
	};
	const time = clock();
	const announcer = createAnnouncer();
	let board = $state<Schemas['BoardUnit'][]>([]);
	let beds = $state<Schemas['BedAvailability'][]>([]);
	let latest = $state<Called | null>(null);
	let online = $state(false);
	let soundOn = $state(false);
	let flash = $state(false);

	const mode = $derived(device.me?.mode ?? 'display_voice');
	const shows = $derived(mode !== 'voice_only');
	const speaks = $derived(mode !== 'display_only');

	async function load() {
		if (!shows) return;
		const r = await call<{ items: Schemas['BoardUnit'][] }>('/api/v1/devices/display/board');
		if (r.data) board = r.data.items;
	}

	// Free beds per care class, for hospitals with wards; counts only.
	async function loadBeds() {
		if (!shows) return;
		const r = await call<{ items: Schemas['BedAvailability'][] }>('/api/v1/devices/display/beds');
		if (r.data) beds = r.data.items;
	}

	async function enableSound() {
		soundOn = await announcer.unlock();
		if (soundOn) void announcer.test();
	}

	/** Fetches the voice once, ahead of the first call. */
	function prepareVoice() {
		if (!speaks) return;
		void announcer.load();
		// A kiosk shell that allows sound without a click needs no button.
		void announcer.unlock().then((ok) => {
			if (ok) soundOn = true;
		});
	}

	onMount(() => {
		void load();
		void loadBeds();
		prepareVoice();
		const bedTimer = setInterval(loadBeds, 60_000);
		let timer: ReturnType<typeof setTimeout> | undefined;
		const stop = follow(
			'/api/v1/devices/display/events',
			(name, data) => {
				if (name === 'device.changed') {
					// The admin moved this display or changed its mode.
					void device.refresh().then(() => {
						board = [];
						beds = [];
						void load();
						void loadBeds();
						prepareVoice();
					});
					return;
				}
				if (name === 'queue.called') {
					latest = data as Called;
					if (shows) {
						flash = true;
						clearTimeout(timer);
						timer = setTimeout(() => (flash = false), 8_000);
					}
					if (speaks && soundOn && latest.call_voice !== 'workstation')
						void announcer.call(latest.queue_code, latest.unit_name);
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
			clearInterval(bedTimer);
			clearTimeout(timer);
		};
	});
</script>

{#snippet soundButton(extra = '')}
	<!-- Browsers only allow sound after a touch or click on the page. -->
	<Button
		variant="ghost"
		type="button"
		class="h-auto hover:bg-background/10 hover:text-background rounded-lg border border-background/40 px-4 py-2 text-lg {extra}"
		onclick={enableSound}
	>
		Aktifkan suara
	</Button>
{/snippet}

{#if !shows}
	<!-- Voice only: a dark, still screen with what staff need to check it works. -->
	<main
		class="grid min-h-dvh place-content-center gap-6 bg-black p-10 text-center text-lg text-white/70"
	>
		<p class="text-2xl font-semibold text-white/85">{device.me?.name}</p>
		<p>Mode suara saja · {device.me?.facility_name}</p>
		{#if !soundOn}
			{@render soundButton('mx-auto text-white')}
		{:else}
			<p>Suara aktif</p>
		{/if}
		{#if latest}
			<p aria-live="polite">Terakhir: {latest.queue_code} · {latest.unit_name}</p>
		{/if}
		{#if !online}<p class="text-amber-300">Terputus, mencoba menyambung lagi</p>{/if}
	</main>
{:else}
	<main
		class="grid min-h-dvh grid-rows-[auto_auto_1fr_auto] gap-8 bg-foreground p-10 text-background"
	>
		<header class="flex items-center justify-between text-2xl">
			<span class="font-semibold">{device.me?.facility_name}</span>
			<span class="flex items-center gap-6 opacity-80">
				{#if speaks && !soundOn}{@render soundButton()}{/if}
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

		<footer class="grid gap-3 text-center">
			{#if beds.length > 0}
				<p class="flex flex-wrap justify-center gap-x-8 gap-y-2 text-2xl">
					<span class="opacity-70">Tempat tidur kosong</span>
					{#each beds as b (b.care_class)}
						<span>
							<span class="font-semibold">{t(`care_class.${b.care_class}`)}</span>
							<span class="tabular-nums">{b.available}</span>
						</span>
					{/each}
				</p>
			{/if}
			<p class="opacity-60">Rosela-SIMRS</p>
		</footer>
	</main>
{/if}
