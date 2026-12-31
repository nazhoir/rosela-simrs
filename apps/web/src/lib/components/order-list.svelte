<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The worklist of the laboratory or radiology: one button per order. -->
<script lang="ts" generics="O extends { id: string; patient_name: string; priority: string }">
	import { Badge, Button, Card } from '@rosela/ui';
	import type { Snippet } from 'svelte';

	let {
		orders,
		selected,
		onopen,
		detail,
		status
	}: {
		orders: O[];
		selected: string | undefined;
		onopen: (id: string) => void;
		detail: Snippet<[O]>;
		status: (order: O) => string;
	} = $props();
</script>

<Card class="min-w-72 flex-[1_1_320px] print:hidden">
	<ul class="grid gap-1">
		{#each orders as o (o.id)}
			<li>
				<Button
					variant="ghost"
					class="h-auto justify-stretch text-left font-normal whitespace-normal grid w-full gap-0.5 rounded-md px-3 py-2 text-left text-sm hover:bg-muted {selected ===
					o.id
						? 'bg-secondary'
						: ''}"
					onclick={() => onopen(o.id)}
				>
					<span class="flex items-center justify-between gap-2">
						<span class="font-semibold">{o.patient_name}</span>
						{#if o.priority === 'urgent'}<Badge tone="danger">Cito</Badge>{/if}
					</span>
					<span class="text-xs text-muted-foreground">{@render detail(o)}</span>
					<span class="text-xs">{status(o)}</span>
				</Button>
			</li>
		{:else}
			<li class="px-3 py-6 text-center text-sm text-muted-foreground">Belum ada permintaan.</li>
		{/each}
	</ul>
</Card>
