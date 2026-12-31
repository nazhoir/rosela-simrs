<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- A payslip on paper. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { formatRupiah } from '@rosela/i18n';
	import Letterhead from '#lib/components/letterhead.svelte';
	import { formatDate } from '#lib/format.js';
	import { formatMonth } from './payroll.js';

	let { slip }: { slip: Schemas['Payslip'] } = $props();
	const of = (kind: Schemas['PayKind']) => slip.lines.filter((l) => l.kind === kind);
</script>

{#snippet part(title: string, kind: Schemas['PayKind'], total: string)}
	<div>
		<p class="border-b pb-1 font-semibold">{title}</p>
		<dl class="grid gap-1 pt-2">
			{#each of(kind) as l, i (i)}
				<div class="flex justify-between gap-4">
					<dt>{l.name}</dt>
					<dd class="tabular-nums">{formatRupiah(l.amount)}</dd>
				</div>
			{:else}
				<p class="text-muted-foreground">Tidak ada</p>
			{/each}
			<div class="flex justify-between gap-4 border-t pt-1 font-semibold">
				<dt>Jumlah</dt>
				<dd class="tabular-nums">{formatRupiah(total)}</dd>
			</div>
		</dl>
	</div>
{/snippet}

<div class="grid gap-4 text-sm">
	<Letterhead />
	<h2 class="text-center text-lg font-bold">Slip gaji {formatMonth(slip.month)}</h2>
	<div class="flex flex-wrap justify-between gap-4">
		<div>
			<p class="font-semibold">{slip.full_name}</p>
			<p>{slip.employee_number}{slip.position ? `, ${slip.position}` : ''}</p>
		</div>
		<div class="sm:text-right">
			<p>{slip.title}, <strong>{slip.number}</strong></p>
			<p>{slip.paid_on ? `Dibayar ${formatDate(slip.paid_on)}` : 'Belum dibayar'}</p>
		</div>
	</div>
	<div class="grid gap-6 sm:grid-cols-2 print:grid-cols-2">
		{@render part('Pendapatan', 'earning', slip.earnings)}
		{@render part('Potongan', 'deduction', slip.deductions)}
	</div>
	<p class="flex justify-between gap-4 border-t pt-2 text-base font-bold">
		<span>Diterima</span>
		<span class="tabular-nums">{formatRupiah(slip.net)}</span>
	</p>
	{#if slip.note}<p class="whitespace-pre-line">{slip.note}</p>{/if}
</div>
