<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The discharge summary (resume medis) of a finished stay. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { formatDateTime, t } from '@rosela/i18n';
	import { Card } from '@rosela/ui';

	let { discharge }: { discharge: NonNullable<Schemas['Admission']['discharge']> } = $props();
</script>

<Card title="Resume medis">
	<dl class="grid gap-1 text-sm sm:grid-cols-[12rem_1fr]">
		<dt class="text-muted-foreground">Pulang</dt>
		<dd>
			{formatDateTime(discharge.discharged_at)} · {discharge.discharged_by_name}
		</dd>
		<dt class="text-muted-foreground">Cara keluar</dt>
		<dd>
			{t(`discharge.kind.${discharge.kind}`)}
			{discharge.referred_to ? `· ${discharge.referred_to}` : ''}
		</dd>
		<dt class="text-muted-foreground">Keadaan keluar</dt>
		<dd>{t(`discharge.condition.${discharge.condition}`)}</dd>
		{#if discharge.time_of_death}
			<dt class="text-muted-foreground">Waktu meninggal</dt>
			<dd>{formatDateTime(discharge.time_of_death)}</dd>
		{/if}
		{#if discharge.reason}
			<dt class="text-muted-foreground">Alasan</dt>
			<dd>{discharge.reason}</dd>
		{/if}
		<dt class="text-muted-foreground">Ringkasan perawatan</dt>
		<dd class="whitespace-pre-line">{discharge.hospital_course}</dd>
		{#if discharge.instructions}
			<dt class="text-muted-foreground">Instruksi</dt>
			<dd class="whitespace-pre-line">{discharge.instructions}</dd>
		{/if}
		{#if discharge.follow_up}
			<dt class="text-muted-foreground">Kontrol</dt>
			<dd>{discharge.follow_up}</dd>
		{/if}
	</dl>
</Card>
