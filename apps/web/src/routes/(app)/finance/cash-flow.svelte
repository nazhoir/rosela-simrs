<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Where cash came from and went to, and what each cash account holds. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { formatRupiah } from '@rosela/i18n';
	import { Card, Table } from '@rosela/ui';
	import { formatDate } from '#lib/format.js';

	let { flow }: { flow: Schemas['CashFlow'] } = $props();
	const net = (l: Schemas['CashFlowLine']) => Number(l.money_in) - Number(l.money_out);
	const groups = $derived([
		['Uang masuk', flow.lines.filter((l) => net(l) > 0)],
		['Uang keluar', flow.lines.filter((l) => net(l) < 0)]
	] as const);
</script>

<Card title="Arus kas {formatDate(flow.from)} sampai {formatDate(flow.to)}">
	{#if !flow.accounts.length}
		<p class="text-sm">
			Tandai akun kas dan bank sebagai akun kas di tampilan Akun supaya arus kas bisa dihitung.
		</p>
	{:else}
		<Table.Root class="w-full text-sm">
			<Table.Body>
				<Table.Row class="font-semibold">
					<Table.Cell>Saldo kas awal</Table.Cell>
					<Table.Cell class="text-right tabular-nums">{formatRupiah(flow.opening)}</Table.Cell>
				</Table.Row>
				{#each groups as [title, lines] (title)}
					<Table.Row>
						<Table.Head class="pt-4 text-left" colspan={2}>{title}</Table.Head>
					</Table.Row>
					{#each lines as l (l.account_id)}
						<Table.Row>
							<Table.Cell class="py-0.5">{l.code} {l.name}</Table.Cell>
							<Table.Cell class="text-right tabular-nums">
								{formatRupiah(Math.abs(net(l)).toFixed(2))}
							</Table.Cell>
						</Table.Row>
					{/each}
					<Table.Row class="border-t font-semibold">
						<Table.Cell>Jumlah {title.toLowerCase()}</Table.Cell>
						<Table.Cell class="text-right tabular-nums">
							{formatRupiah(Math.abs(lines.reduce((s, l) => s + net(l), 0)).toFixed(2))}
						</Table.Cell>
					</Table.Row>
				{/each}
				<Table.Row class="border-t-2 text-base font-bold">
					<Table.Cell class="pt-2">Saldo kas akhir</Table.Cell>
					<Table.Cell class="pt-2 text-right tabular-nums">{formatRupiah(flow.closing)}</Table.Cell>
				</Table.Row>
				{#each flow.accounts as a (a.account_id)}
					<Table.Row>
						<Table.Cell class="py-0.5 pl-6 text-muted-foreground">{a.code} {a.name}</Table.Cell>
						<Table.Cell class="text-right text-muted-foreground tabular-nums">
							{formatRupiah(a.closing)}
						</Table.Cell>
					</Table.Row>
				{/each}
			</Table.Body>
		</Table.Root>
	{/if}
</Card>
