<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- A written operation report. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { formatDateTime } from '@rosela/i18n';
	import { Card } from '@rosela/ui';

	let { report }: { report: Schemas['OperationReport'] } = $props();
</script>

<Card title="Laporan operasi">
	<dl class="grid gap-2 text-sm">
		<div>
			<dt class="text-muted-foreground">Diagnosis pra operasi</dt>
			<dd>{report.preoperative_diagnosis}</dd>
		</div>
		<div>
			<dt class="text-muted-foreground">Diagnosis pasca operasi</dt>
			<dd>{report.postoperative_diagnosis}</dd>
		</div>
		<div>
			<dt class="text-muted-foreground">Tindakan</dt>
			<dd class="whitespace-pre-line">{report.procedure_performed}</dd>
		</div>
		{#if report.findings}
			<div>
				<dt class="text-muted-foreground">Temuan</dt>
				<dd class="whitespace-pre-line">{report.findings}</dd>
			</div>
		{/if}
		<div>
			<dt class="text-muted-foreground">Komplikasi</dt>
			<dd>{report.complications ?? 'Tidak ada'}</dd>
		</div>
		{#if report.blood_loss_ml != null}
			<div>
				<dt class="text-muted-foreground">Perdarahan</dt>
				<dd>{report.blood_loss_ml} ml</dd>
			</div>
		{/if}
		{#if report.specimen}
			<div>
				<dt class="text-muted-foreground">Spesimen</dt>
				<dd>{report.specimen}</dd>
			</div>
		{/if}
		{#if report.implant}
			<div>
				<dt class="text-muted-foreground">Implan</dt>
				<dd>{report.implant}</dd>
			</div>
		{/if}
	</dl>
	<p class="mt-2 text-xs text-muted-foreground">
		{report.author_name}, {formatDateTime(report.written_at)}
	</p>
</Card>
