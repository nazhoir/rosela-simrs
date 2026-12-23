<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- A plain table with a header row and an empty state. -->
<script lang="ts" generics="T">
	import type { Snippet } from 'svelte';

	let {
		columns,
		rows,
		row,
		empty = 'Belum ada data.'
	}: { columns: string[]; rows: T[]; row: Snippet<[T]>; empty?: string } = $props();
</script>

<div class="overflow-x-auto">
	<table class="w-full text-left text-sm">
		<thead class="border-b text-muted-foreground">
			<tr>
				{#each columns as column (column)}
					<th class="px-3 py-2 font-medium">{column}</th>
				{/each}
			</tr>
		</thead>
		<tbody class="divide-y">
			{#each rows as item, i (i)}
				<tr class="hover:bg-muted/50">{@render row(item)}</tr>
			{:else}
				<tr>
					<td class="px-3 py-6 text-center text-muted-foreground" colspan={columns.length}>
						{empty}
					</td>
				</tr>
			{/each}
		</tbody>
	</table>
</div>
