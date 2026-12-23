<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<script lang="ts">
	import './layout.css';

	let { children } = $props();
</script>

<svelte:head><title>Rosela-SIMRS Kiosk</title></svelte:head>
<svelte:window oncontextmenu={(e) => e.preventDefault()} />

{@render children()}
