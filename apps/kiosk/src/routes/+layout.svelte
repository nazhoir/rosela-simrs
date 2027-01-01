<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<script lang="ts">
	import './layout.css';
	import { onMount } from 'svelte';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { device } from '#lib/device.svelte.js';
	import Pairing from '#lib/pairing.svelte';

	let { children } = $props();
	onMount(() => device.load());

	// Each kind of device has one screen; the API refuses it the other one.
	const homes = {
		kiosk: '/',
		queue_display: '/display',
		attendance_station: '/attendance'
	} as const;
	const home = $derived(homes[device.me?.kind ?? 'kiosk']);
	const atHome = $derived(page.route.id === home);
	$effect(() => {
		if (device.me && !atHome) void goto(resolve(home), { replaceState: true });
	});
</script>

<svelte:head><title>Rosela-SIMRS Kiosk</title></svelte:head>
<svelte:window oncontextmenu={(e) => e.preventDefault()} />

{#if !device.checked || (device.me && !atHome)}
	<div class="grid min-h-dvh place-items-center text-muted-foreground">Memuat…</div>
{:else if device.me}
	{@render children()}
{:else}
	<Pairing />
{/if}
