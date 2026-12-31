<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The report of a pathology or microbiology study, to read and print. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { formatDateTime, t } from '@rosela/i18n';
	import { Table } from '@rosela/ui';

	let { report }: { report: Schemas['StudyReport'] } = $props();
	const findings = $derived(report.findings);
</script>

{#snippet part(label: string, text: string | null | undefined)}
	{#if text}
		<div>
			<p class="text-xs font-semibold text-muted-foreground">{label}</p>
			<p class="whitespace-pre-line">{text}</p>
		</div>
	{/if}
{/snippet}

<div class="grid gap-3 text-sm">
	{#if findings.kind === 'pathology'}
		{@render part('Makroskopik', findings.macroscopic)}
		{@render part('Mikroskopik', findings.microscopic)}
		{@render part('Pulasan khusus dan imunohistokimia', findings.stains)}
	{:else}
		{@render part('Mikroskopik langsung', findings.microscopy)}
		{@render part('Biakan', t(`lab.growth.${findings.growth}`))}
		{#each findings.isolates ?? [] as i, n (n)}
			<div class="grid gap-1.5 break-inside-avoid">
				<p>
					<strong class="italic">{i.organism}</strong>
					{i.quantity ? ` · ${i.quantity}` : ''}
					{#if i.resistance}<span class="font-semibold text-destructive">
							· {i.resistance}
						</span>{/if}
				</p>
				{#if i.antibiotics?.length}
					<Table.Root class="w-full text-left">
						<Table.Header>
							<Table.Row>
								<Table.Head class="py-1">Antibiotik</Table.Head>
								<Table.Head class="py-1">Hasil</Table.Head>
								<Table.Head class="py-1">MIC</Table.Head>
								<Table.Head class="py-1">Zona (mm)</Table.Head>
							</Table.Row>
						</Table.Header>
						<Table.Body>
							{#each i.antibiotics as a (a.antibiotic)}
								<Table.Row>
									<Table.Cell class="py-1">{a.antibiotic}</Table.Cell>
									<Table.Cell class="py-1 {a.result === 'resistant' ? 'font-semibold' : ''}">
										{t(`lab.susceptibility.${a.result}`)}
									</Table.Cell>
									<Table.Cell class="py-1 tabular-nums">{a.mic ?? '-'}</Table.Cell>
									<Table.Cell class="py-1 tabular-nums">{a.zone_mm ?? '-'}</Table.Cell>
								</Table.Row>
							{/each}
						</Table.Body>
					</Table.Root>
				{/if}
			</div>
		{/each}
	{/if}
	{@render part('Kesimpulan', report.conclusion)}
	{@render part('Saran', report.suggestion)}
	<p class="text-xs text-muted-foreground">
		{#if report.released_at}
			Dirilis {report.released_by_name} · {formatDateTime(report.released_at)}
		{:else}
			Draf {report.written_by_name} · {formatDateTime(report.written_at)}
		{/if}
		{#if report.correction_reason}<span class="block">
				Koreksi: {report.correction_reason}
			</span>{/if}
	</p>
</div>
