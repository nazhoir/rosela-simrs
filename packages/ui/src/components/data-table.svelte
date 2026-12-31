<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The shadcn-svelte table with a header row and an empty state. The `row`
     snippet renders the cells of one row (Table.Cell). -->
<script lang="ts" generics="T">
	import type { Snippet } from 'svelte';
	import * as Table from './ui/table/index.js';

	let {
		columns,
		rows,
		row,
		empty = 'Belum ada data.'
	}: { columns: string[]; rows: T[]; row: Snippet<[T]>; empty?: string } = $props();
</script>

<Table.Root>
	<Table.Header>
		<Table.Row class="hover:bg-transparent">
			{#each columns as column (column)}
				<Table.Head class="px-3 text-muted-foreground">{column}</Table.Head>
			{/each}
		</Table.Row>
	</Table.Header>
	<Table.Body>
		{#each rows as item, i (i)}
			<Table.Row>{@render row(item)}</Table.Row>
		{:else}
			<Table.Row class="hover:bg-transparent">
				<Table.Cell class="px-3 py-6 text-center text-muted-foreground" colspan={columns.length}>
					{empty}
				</Table.Cell>
			</Table.Row>
		{/each}
	</Table.Body>
</Table.Root>
