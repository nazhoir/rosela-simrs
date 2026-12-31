<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- What the answers to a clinical form come to: alerts, the conclusion with
     what to do, and the scores. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { Alert } from '@rosela/ui';
	import { levelAlert } from '#lib/clinical-forms.js';

	let {
		result,
		open = 0,
		concludes = true
	}: {
		result: Schemas['FormResult'] | null;
		open?: number;
		/** The form comes to a conclusion once it is complete. */
		concludes?: boolean;
	} = $props();
</script>

<div class="grid gap-3" aria-live="polite">
	{#if result?.outside_group}
		<Alert>
			Pasien ini di luar kelompok sasaran formulir. Tafsirkan hasilnya dengan hati-hati.
		</Alert>
	{/if}
	{#each result?.alerts ?? [] as a (a.label)}
		<Alert tone={levelAlert(a.level)}>
			<strong>{a.label}.</strong>
			{a.advice ?? ''}
		</Alert>
	{/each}
	{#if result?.conclusion}
		<Alert tone={levelAlert(result.conclusion.level)}>
			<p class="text-xs">Kesimpulan</p>
			<p class="text-lg font-bold">{result.conclusion.label}</p>
			{#if result.conclusion.advice}<p>{result.conclusion.advice}</p>{/if}
		</Alert>
	{:else if open > 0}
		<p class="text-sm text-muted-foreground">
			{concludes
				? `Kesimpulan muncul setelah ${open} pertanyaan yang tersisa dijawab.`
				: `Masih ada ${open} pertanyaan wajib yang belum dijawab.`}
		</p>
	{/if}
	{#each result?.scores ?? [] as s (s.id)}
		<p class="flex items-baseline justify-between gap-3 text-sm">
			<span>{s.label}</span>
			<strong class="font-heading text-2xl tabular-nums">{s.value}</strong>
		</p>
	{/each}
</div>
