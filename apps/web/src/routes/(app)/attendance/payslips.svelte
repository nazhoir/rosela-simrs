<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The signed-in employee's own payslips. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { formatRupiah } from '@rosela/i18n';
	import { Button, Card, Dialog } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import { session } from '#lib/session.svelte.js';
	import { formatMonth } from '../payroll/payroll.js';
	import Payslip from '../payroll/payslip.svelte';

	let slips = $state<Schemas['Payslip'][]>([]);
	let shown = $state<Schemas['Payslip'] | null>(null);

	$effect(() => {
		api
			.GET('/api/v1/facilities/{facility_id}/hr/me/payslips', {
				params: { path: { facility_id: session.facilityId! } }
			})
			.then(({ data }) => (slips = data?.items ?? []));
	});
</script>

{#if slips.length}
	<Card title="Slip gaji">
		<ul class="grid gap-2 text-sm">
			{#each slips as s (s.id)}
				<li class="flex flex-wrap items-center justify-between gap-2">
					<span>{formatMonth(s.month)}, {s.title}</span>
					<span class="flex items-center gap-3">
						<strong class="tabular-nums">{formatRupiah(s.net)}</strong>
						<Button size="sm" variant="outline" onclick={() => (shown = s)}>Lihat</Button>
					</span>
				</li>
			{/each}
		</ul>
	</Card>
{/if}
<Dialog open={shown !== null} title="Slip gaji" size="lg" onclose={() => (shown = null)}>
	{#if shown}<Payslip slip={shown} />{/if}
</Dialog>
