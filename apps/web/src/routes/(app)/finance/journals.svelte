<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The journals of a period; a manual one can be reversed with a reason. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { formatDateTime, formatRupiah, t } from '@rosela/i18n';
	import { Badge, Button, Card, Input, Table } from '@rosela/ui';
	import { formatDate } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';

	let {
		journals,
		reasons = $bindable(),
		onreverse
	}: {
		journals: Schemas['Journal'][];
		/** What was typed as the reason for reversing, by journal. */
		reasons: Record<string, string>;
		onreverse: (id: string) => void;
	} = $props();

	const canWrite = session.can('finance.journal.write');
</script>

<Card>
	<ul class="grid gap-3">
		{#each journals as j (j.id)}
			<li class="rounded-lg border p-3 text-sm">
				<div class="flex flex-wrap items-start justify-between gap-2">
					<div>
						<p class="font-semibold">{j.number} · {formatDate(j.entry_date)}</p>
						<p>{j.description}</p>
						<p class="text-xs text-muted-foreground">
							{j.posted_by_name ?? 'Otomatis'} · {formatDateTime(j.posted_at)}
						</p>
					</div>
					<span class="flex gap-1">
						<Badge>{t(`journal.source.${j.source}`)}</Badge>
						{#if j.reversed_by}<Badge tone="danger">Dibalik</Badge>{/if}
					</span>
				</div>
				<Table.Root class="mt-2 w-full">
					<Table.Body>
						{#each j.lines as l, i (i)}
							<Table.Row>
								<Table.Cell class="py-0.5 {Number(l.credit) > 0 ? 'pl-6' : ''}">
									{l.account_code}
									{l.account_name}
									{l.memo ? `· ${l.memo}` : ''}
								</Table.Cell>
								<Table.Cell class="w-36 text-right tabular-nums">
									{Number(l.debit) > 0 ? formatRupiah(l.debit) : ''}
								</Table.Cell>
								<Table.Cell class="w-36 text-right tabular-nums">
									{Number(l.credit) > 0 ? formatRupiah(l.credit) : ''}
								</Table.Cell>
							</Table.Row>
						{/each}
					</Table.Body>
				</Table.Root>
				{#if canWrite && j.source === 'manual' && !j.reversed_by}
					<div class="mt-2 flex flex-wrap items-end gap-2 print:hidden">
						<Input aria-label="Alasan pembalik" placeholder="Alasan" bind:value={reasons[j.id]} />
						<Button
							size="sm"
							variant="ghost"
							disabled={!reasons[j.id]?.trim()}
							onclick={() => onreverse(j.id)}
						>
							Buat jurnal pembalik
						</Button>
					</div>
				{/if}
			</li>
		{:else}
			<li class="text-sm text-muted-foreground">Tidak ada jurnal pada periode ini.</li>
		{/each}
	</ul>
</Card>
