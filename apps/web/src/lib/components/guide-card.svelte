<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- On the home page: the user's own guide, how far they are, and the next
     step to do. -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { Button, Card, Progress } from '@rosela/ui';
	import { GuideProgress, guideFor, guides } from '#lib/guides.svelte.js';
	import { session } from '#lib/session.svelte.js';

	const guide = guides.find((g) => g.id === guideFor((perm) => session.can(perm)))!;
	const progress = new GuideProgress(session.me?.user_id ?? 'anonymous');
	const steps = guide.sections.flatMap((s) => s.steps);
	const done = $derived(steps.filter((s) => progress.done[s.id]).length);
	const next = $derived(steps.find((s) => !progress.done[s.id]) ?? null);
</script>

<Card title={guide.title} description={guide.summary}>
	{#snippet actions()}
		<Button size="sm" variant={next ? 'default' : 'outline'} href={resolve('/(app)/guide')}>
			{next ? (done ? 'Lanjutkan panduan' : 'Mulai panduan') : 'Buka panduan'}
		</Button>
	{/snippet}
	<div class="grid gap-2">
		<div class="flex flex-wrap items-center gap-3">
			<Progress value={done} max={steps.length} class="h-2 max-w-sm flex-1" aria-label="Kemajuan" />
			<span class="text-sm text-muted-foreground tabular-nums">
				{done} dari {steps.length} langkah selesai
			</span>
		</div>
		{#if next}
			<p class="text-sm">
				<span class="text-muted-foreground">Langkah berikutnya:</span>
				<span class="font-medium">{next.title}</span>
			</p>
		{:else}
			<p class="text-sm text-muted-foreground">Semua langkah sudah selesai.</p>
		{/if}
	</div>
</Card>
