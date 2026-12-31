<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The questions of a clinical form as inputs, one kind of input for each
     kind of answer. Only the questions that apply are shown. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import {
		Button,
		Card,
		Checkbox,
		Field,
		FieldLegend,
		FieldSet,
		Input,
		Select,
		Textarea
	} from '@rosela/ui';
	import PhraseInput from '#lib/components/phrase-input.svelte';
	import TemplatePicker from '#lib/components/template-picker.svelte';
	import { showNumber, type Answers, type Item } from '#lib/clinical-forms.js';
	import { toggle } from '#lib/forms.js';

	let {
		definition,
		typed = $bindable(),
		asked,
		calculated,
		errors,
		onchange
	}: {
		definition: Schemas['FormDefinition'];
		/** Answers as typed. */
		typed: Answers;
		asked: ReadonlySet<string>;
		/** Answers worked out by the server. */
		calculated: Answers;
		/** Messages by question. */
		errors: Record<string, string>;
		onchange: () => void;
	} = $props();

	function set(id: string, value: unknown) {
		typed = { ...typed, [id]: value };
		onchange();
	}
	const list = (id: string) => (Array.isArray(typed[id]) ? (typed[id] as string[]) : []);
	const text = (id: string) => String(typed[id] ?? '');
	const idOf = (item: Item) => `q-${item.id}`;
	const labelOf = (item: Item) => (item.optional ? `${item.label} (opsional)` : item.label);
	const shown = (section: Schemas['FormSection']) => section.items.filter((i) => asked.has(i.id));
	const range = (item: Item) =>
		item.kind === 'number' && item.min != null && item.max != null
			? `${showNumber(item.min)} sampai ${showNumber(item.max)}${item.unit ? ` ${item.unit}` : ''}`
			: undefined;
	/** Phrases already chosen; plans are offered for these problems. */
	const problems = $derived(
		definition.sections
			.flatMap((s) => s.items)
			.filter((i) => i.kind === 'phrases' && !i.phrases?.endsWith('.plan'))
			.flatMap((i) => list(i.id))
	);
	/** Few and short options are buttons; the rest is a list to open. */
	const asButtons = (item: Item) =>
		(item.options?.length ?? 0) <= 4 && (item.options ?? []).every((o) => o.label.length <= 32);
</script>

{#snippet choices(item: Item, options: { value: unknown; label: string }[])}
	<div class="flex flex-wrap gap-1.5" role="group" aria-label={item.label}>
		{#each options as o (o.label)}
			<Button
				size="sm"
				variant={typed[item.id] === o.value ? 'default' : 'outline'}
				aria-pressed={typed[item.id] === o.value}
				onclick={() => set(item.id, typed[item.id] === o.value ? undefined : o.value)}
			>
				{o.label}
			</Button>
		{/each}
	</div>
{/snippet}

{#snippet question(item: Item)}
	{#if item.kind === 'yes_no' || (item.kind === 'choice' && asButtons(item))}
		<div
			class="flex flex-wrap items-center justify-between gap-x-6 gap-y-2 border-b pb-3 last:border-0 last:pb-0"
		>
			<div class="min-w-56 flex-1">
				<p class="text-sm font-medium">{labelOf(item)}</p>
				{#if item.hint}<p class="text-xs text-muted-foreground">{item.hint}</p>{/if}
				{#if errors[item.id]}<p class="text-xs text-destructive">{errors[item.id]}</p>{/if}
			</div>
			{@render choices(
				item,
				item.kind === 'yes_no'
					? [
							{ value: true, label: 'Ya' },
							{ value: false, label: 'Tidak' }
						]
					: (item.options ?? [])
			)}
		</div>
	{:else if item.kind === 'multi'}
		<FieldSet class="grid gap-1.5 sm:grid-cols-2">
			<FieldLegend class="mb-1 text-sm font-medium">{labelOf(item)}</FieldLegend>
			{#each item.options ?? [] as o (o.value)}
				<label class="flex items-center gap-2 text-sm">
					<Checkbox
						checked={list(item.id).includes(o.value)}
						onCheckedChange={(c) => set(item.id, toggle(list(item.id), o.value, c))}
					/>
					{o.label}
				</label>
			{/each}
		</FieldSet>
	{:else if item.kind === 'calculated'}
		<p class="flex items-baseline gap-2 text-sm">
			<span class="text-muted-foreground">{item.label}</span>
			<strong class="tabular-nums">
				{typeof calculated[item.id] === 'number'
					? `${showNumber(calculated[item.id] as number)} ${item.unit ?? ''}`
					: '-'}
			</strong>
		</p>
	{:else}
		<Field
			label={item.unit ? `${labelOf(item)}, ${item.unit}` : labelOf(item)}
			id={idOf(item)}
			hint={item.hint ?? undefined}
			error={errors[item.id]}
		>
			{#if item.kind === 'choice'}
				<Select
					id={idOf(item)}
					value={text(item.id)}
					onchange={(e: Event) => set(item.id, (e.currentTarget as HTMLSelectElement).value)}
				>
					<option value="">Pilih</option>
					{#each item.options ?? [] as o (o.value)}<option value={o.value}>{o.label}</option>{/each}
				</Select>
			{:else if item.kind === 'phrases'}
				<PhraseInput
					id={idOf(item)}
					list={item.phrases ?? ''}
					value={list(item.id)}
					{problems}
					onchange={(v) => set(item.id, v)}
				/>
			{:else if item.kind === 'long_text'}
				{#if item.phrases}
					<TemplatePicker
						list={item.phrases}
						text={text(item.id)}
						onpick={(v) => set(item.id, v)}
					/>
				{/if}
				<Textarea
					id={idOf(item)}
					rows={2}
					value={text(item.id)}
					oninput={(e: Event) => set(item.id, (e.currentTarget as HTMLTextAreaElement).value)}
				/>
			{:else}
				<Input
					id={idOf(item)}
					class="max-w-xs"
					type={item.kind === 'date' ? 'date' : 'text'}
					inputmode={item.kind === 'number' ? 'decimal' : undefined}
					placeholder={range(item)}
					invalid={!!errors[item.id]}
					value={text(item.id)}
					oninput={(e: Event) => set(item.id, (e.currentTarget as HTMLInputElement).value)}
				/>
			{/if}
		</Field>
	{/if}
{/snippet}

{#each definition.sections as section (section.title)}
	{#if shown(section).length > 0}
		<Card title={section.title} description={section.hint ?? undefined} contentClass="grid gap-3">
			{#each shown(section) as item (item.id)}{@render question(item)}{/each}
		</Card>
	{/if}
{/each}
