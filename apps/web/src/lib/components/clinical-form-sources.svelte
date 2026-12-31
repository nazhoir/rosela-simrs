<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Where the questions, points and cut-offs of a form come from. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { Alert } from '@rosela/ui';

	let { definition }: { definition: Schemas['FormDefinition'] } = $props();
</script>

{#if definition.description}
	<Alert>{definition.description}</Alert>
{/if}
<div class="text-xs text-muted-foreground">
	<p>Sumber:</p>
	<ul class="grid gap-0.5">
		{#each definition.sources as s (s.citation)}
			<li>
				{#if s.url}
					<a class="underline" href={s.url} target="_blank" rel="external noopener noreferrer">
						{s.citation}
					</a>
				{:else}{s.citation}{/if}
			</li>
		{/each}
	</ul>
</div>
