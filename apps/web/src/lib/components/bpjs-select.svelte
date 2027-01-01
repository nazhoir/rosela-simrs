<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- A choice from a short reference of BPJS, asked when it is shown. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText } from '@rosela/i18n';
	import { Field, Select } from '@rosela/ui';
	import { askTerms } from '#lib/bpjs.js';
	import type { Term } from '#lib/bpjs-terms.js';

	let {
		id,
		label,
		lookup,
		query = {},
		value = $bindable(),
		empty = 'Pilih',
		onpick
	}: {
		id: string;
		label: string;
		lookup: Schemas['BpjsLookup'];
		query?: Partial<Record<Schemas['LookupParam'], string>>;
		value: string;
		empty?: string;
		onpick?: (term: Term | null) => void;
	} = $props();
	let terms = $state<Term[]>([]);
	let failure = $state<string | undefined>();

	$effect(() => {
		void askTerms(lookup, { ...query }).then((r) => {
			terms = r.terms ?? [];
			failure = r.error ? errorText(r.error) : undefined;
		});
	});
</script>

<Field {label} {id} error={failure}>
	<Select {id} bind:value onchange={() => onpick?.(terms.find((x) => x.code === value) ?? null)}>
		<option value="">{empty}</option>
		{#if value && !terms.some((x) => x.code === value)}
			<option {value}>{value}</option>
		{/if}
		{#each terms as x (x.code)}<option value={x.code}>{x.name || x.code}</option>{/each}
	</Select>
</Field>
