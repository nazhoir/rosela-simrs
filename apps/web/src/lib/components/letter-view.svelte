<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- A letter or consent as it is printed: letterhead, number, text and the
     signatures. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import Letterhead from '#lib/components/letterhead.svelte';
	import { dayOf, formatDate } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';

	let { record }: { record: Schemas['FormRecord'] } = $props();

	const signers = $derived(
		(record.definition.signers ?? []).map((s) => ({
			...s,
			given: record.signatures.find((x) => x.role === s.id)
		}))
	);
	const place = $derived(session.facility?.facility.regency);
</script>

<article
	class="mx-auto grid w-full max-w-3xl gap-5 rounded-lg border bg-card p-6 text-sm print:border-0 print:p-0"
>
	<Letterhead />
	<div class="text-center">
		<h2 class="font-heading text-lg font-bold uppercase underline">{record.title}</h2>
		{#if record.definition.letter?.number_code}
			<p>Nomor: {record.number ?? '(diberikan saat ditandatangani)'}</p>
		{/if}
	</div>
	<div class="grid gap-3 leading-relaxed">
		{#each record.letter as p, n (n)}<p class="whitespace-pre-line">{p}</p>{/each}
	</div>
	<div class="flex flex-wrap justify-between gap-x-8 gap-y-6 break-inside-avoid pt-2 text-center">
		{#each signers as s (s.id)}
			{#if s.given || !s.optional}
				<div class="grid min-w-44 flex-1 content-end gap-1">
					<p>{s.label},</p>
					<div class="h-20">
						{#if s.given?.drawing}
							<svg
								viewBox="0 0 400 160"
								class="mx-auto h-full"
								role="img"
								aria-label="Tanda tangan"
							>
								<path
									d={s.given.drawing}
									fill="none"
									stroke="currentColor"
									stroke-width="3"
									stroke-linecap="round"
									stroke-linejoin="round"
								/>
							</svg>
						{/if}
					</div>
					<p class="font-semibold underline">{s.given?.name ?? '................'}</p>
				</div>
			{/if}
		{/each}
		<div class="grid min-w-44 flex-1 content-end gap-1">
			<p>
				{place ? `${place}, ` : ''}{formatDate(dayOf(record.signed_at ?? record.created_at))}
			</p>
			<div class="h-20"></div>
			<p class="font-semibold underline">{record.author_name}</p>
		</div>
	</div>
</article>
