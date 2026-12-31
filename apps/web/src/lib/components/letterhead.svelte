<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The facility's name, address and phone on top of what it gives out. -->
<script lang="ts">
	import { session } from '#lib/session.svelte.js';

	const f = $derived(session.facility?.facility);
	const place = $derived([f?.address, f?.regency, f?.province].filter(Boolean).join(', '));
	const contact = $derived([f?.phone, f?.email].filter(Boolean).join(' · '));
</script>

{#if f}
	<div class="border-b-2 border-foreground pb-3 text-center">
		<p class="font-heading text-xl font-extrabold">{f.name}</p>
		{#if place}<p class="text-sm">{place}</p>{/if}
		{#if contact}<p class="text-sm">{contact}</p>{/if}
	</div>
{/if}
