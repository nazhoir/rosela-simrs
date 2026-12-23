<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<script lang="ts">
	import './layout.css';
	import { onMount } from 'svelte';
	import { device } from '#lib/device.svelte.js';
	import Pairing from '#lib/pairing.svelte';

	let { children } = $props();
	onMount(() => device.load());
</script>

<svelte:head><title>Rosela-SIMRS Kiosk</title></svelte:head>
<svelte:window oncontextmenu={(e) => e.preventDefault()} />

{#if !device.checked}
	<div class="grid min-h-dvh place-items-center text-muted-foreground">Memuat…</div>
{:else if device.me}
	{@render children()}
{:else}
	<Pairing />
{/if}
