<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- A list of phrases: picked from the facility's own list or typed. The
     plans of a nursing problem come first when the problem was chosen. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { Button, Checkbox, Input } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import { toggle } from '#lib/forms.js';
	import { session } from '#lib/session.svelte.js';

	let {
		id,
		list,
		value,
		problems = [],
		onchange
	}: {
		id: string;
		/** The list, with `.plan` for the plans that belong to its phrases. */
		list: string;
		value: string[];
		/** The problems chosen in the same form. */
		problems?: string[];
		onchange: (value: string[]) => void;
	} = $props();

	let phrases = $state<Schemas['Phrase'][]>([]);
	let typed = $state('');
	const plans = $derived(list.endsWith('.plan'));

	$effect(() => {
		api
			.GET('/api/v1/facilities/{facility_id}/phrases', {
				params: {
					path: { facility_id: session.facilityId! },
					query: { list: list.replace('.plan', '') }
				}
			})
			.then(({ data }) => (phrases = data?.items ?? []));
	});

	const offered = $derived.by(() => {
		const chosen = phrases.filter((x) => !x.parent_id && problems.includes(x.title));
		const mine = phrases.filter((x) =>
			plans ? chosen.some((c) => c.id === x.parent_id) : !x.parent_id
		);
		return [...new Set(mine.map((x) => x.title))];
	});
	const own = $derived(value.filter((v) => !offered.includes(v)));

	function add() {
		const text = typed.trim();
		if (text) onchange(toggle(value, text, true));
		typed = '';
	}
</script>

<div class="grid gap-1.5">
	{#each [...offered, ...own] as phrase (phrase)}
		<label class="flex items-center gap-2 text-sm">
			<Checkbox
				checked={value.includes(phrase)}
				onCheckedChange={(on) => onchange(toggle(value, phrase, on))}
			/>
			{phrase}
		</label>
	{/each}
	<div class="flex gap-2">
		<Input
			{id}
			bind:value={typed}
			placeholder="Tulis lainnya"
			onkeydown={(e: KeyboardEvent) => {
				if (e.key === 'Enter') {
					e.preventDefault();
					add();
				}
			}}
			onblur={add}
		/>
		<Button variant="outline" onclick={add}>Tambah</Button>
	</div>
</div>
