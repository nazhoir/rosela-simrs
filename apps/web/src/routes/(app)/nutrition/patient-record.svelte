<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- One patient's diets, malnutrition screenings (MST) and care notes. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { formatDateTime, t } from '@rosela/i18n';
	import { Badge, Button, Card } from '@rosela/ui';
	import { formatDate } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';

	let {
		record,
		patient,
		onorder,
		onscreening,
		oncare
	}: {
		record: Schemas['NutritionRecord'];
		/** The patient's line in the meal list, when there is one. */
		patient: Schemas['MealListEntry'] | undefined;
		onorder: () => void;
		onscreening: () => void;
		oncare: () => void;
	} = $props();

	const can = {
		order: session.can('nutrition.order.write'),
		screen: session.can('nutrition.screening.record'),
		care: session.can('nutrition.care.write')
	};
</script>

<Card
	title={patient?.patient_name ?? 'Pasien'}
	description={patient
		? `${patient.ward_name} · ${patient.room_name ?? ''} ${patient.bed_code ?? ''}`
		: undefined}
>
	<h3 class="text-sm font-semibold">Riwayat diet</h3>
	<ul class="mt-1 grid gap-1 text-sm">
		{#each record.orders as o (o.id)}
			<li>
				<strong>{o.diet_name}</strong> mulai {formatDate(o.starts_on)}
				{t(`meal.${o.starts_meal}`).toLowerCase()}
				{o.restrictions ? `· ${o.restrictions}` : ''}
				<span class="block text-xs text-muted-foreground">
					{o.ordered_by_name}, {formatDateTime(o.ordered_at)}
				</span>
			</li>
		{:else}
			<li class="text-muted-foreground">Belum ada diet.</li>
		{/each}
	</ul>
	{#if can.order}
		<Button class="mt-3" size="sm" variant="outline" onclick={onorder}>Atur diet</Button>
	{/if}
</Card>

<Card title="Skrining gizi (MST)">
	<ul class="grid gap-1 text-sm">
		{#each record.screenings as s (s.id)}
			<li>
				Skor {s.score}
				{#if s.at_risk}<Badge tone="danger">Berisiko</Badge>{:else}<Badge tone="success">
						Tidak berisiko
					</Badge>{/if}
				<span class="block text-xs text-muted-foreground">
					{t(`mst.weight_loss.${s.weight_loss}`)}{s.poor_appetite ? ', nafsu makan berkurang' : ''}
					· {s.recorded_by_name}, {formatDateTime(s.recorded_at)}
				</span>
			</li>
		{:else}
			<li class="text-muted-foreground">Belum diskrining.</li>
		{/each}
	</ul>
	{#if can.screen}
		<Button class="mt-3" size="sm" variant="outline" onclick={onscreening}>Isi skrining</Button>
	{/if}
</Card>

<Card title="Asuhan gizi">
	<ul class="grid gap-3 text-sm">
		{#each record.care_notes as n (n.id)}
			<li>
				<p><strong>Asesmen:</strong> {n.assessment}</p>
				<p><strong>Diagnosis gizi:</strong> {n.diagnosis}</p>
				<p><strong>Intervensi:</strong> {n.intervention}</p>
				{#if n.monitoring}<p><strong>Monitoring:</strong> {n.monitoring}</p>{/if}
				<p class="text-xs text-muted-foreground">
					{n.author_name}, {formatDateTime(n.written_at)}
				</p>
			</li>
		{:else}
			<li class="text-muted-foreground">Belum ada catatan asuhan gizi.</li>
		{/each}
	</ul>
	{#if can.care}
		<Button class="mt-3" size="sm" variant="outline" onclick={oncare}>Tulis catatan</Button>
	{/if}
</Card>
