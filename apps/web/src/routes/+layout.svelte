<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<script lang="ts">
	import './layout.css';
	import DesktopGate from '#lib/components/desktop-gate.svelte';

	let { children } = $props();
</script>

<svelte:head><title>Rosela-SIMRS</title></svelte:head>

<DesktopGate>{@render children()}</DesktopGate>
