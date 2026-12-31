<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- One compounded drug: what it is made of and how the patient takes it. -->
<script lang="ts" module>
	import type { Schemas } from '@rosela/api-client';

	export type Ingredient = {
		drug_id: string;
		drug_name: string;
		per_unit: string;
		quantity: string;
		/** Known for a drug picked here, to count the quantity. */
		drug?: Schemas['Drug'];
	};
	export type CompoundDraft = {
		name: string;
		method: string;
		quantity: string;
		unit: string;
		dose: string;
		frequency: string;
		route: Schemas['Route'];
		instructions: string;
		items: Ingredient[];
	};
</script>

<script lang="ts">
	import { t } from '@rosela/i18n';
	import { Button, Dialog, Field, Input, Select } from '@rosela/ui';
	import CodeSearch from '#lib/components/code-search.svelte';
	import FormActions from '#lib/components/form-actions.svelte';
	import { compoundQuantity } from '#lib/prescription.js';

	let {
		open,
		initial,
		methods,
		routes,
		search,
		error,
		busy,
		onclose,
		onsave
	}: {
		open: boolean;
		/** The compound being changed, or null for a new one. */
		initial: CompoundDraft | null;
		methods: Schemas['CompoundingMethod'][];
		routes: readonly Schemas['Route'][];
		search: (q: string) => Promise<Schemas['Drug'][]>;
		error: string | null;
		busy: boolean;
		onclose: () => void;
		onsave: (compound: CompoundDraft) => void;
	} = $props();

	const fresh = (): CompoundDraft => ({
		name: '',
		method: methods[0]?.name ?? 'Puyer',
		quantity: '',
		unit: methods[0]?.unit ?? 'bungkus',
		dose: `1 ${methods[0]?.unit ?? 'bungkus'}`,
		frequency: '',
		route: 'oral',
		instructions: '',
		items: []
	});
	let form = $state<CompoundDraft>(fresh());
	$effect(() => {
		if (open) form = initial ? structuredClone($state.snapshot(initial)) : fresh();
	});

	function chooseMethod() {
		const method = methods.find((m) => m.name === form.method);
		if (!method) return;
		form.unit = method.unit;
		form.dose = `1 ${method.unit}`;
	}

	function pick(d: Schemas['Drug']) {
		if (form.items.some((i) => i.drug_id === d.id)) return;
		form.items.push({
			drug_id: d.id,
			drug_name: d.strength ? `${d.name} ${d.strength}` : d.name,
			per_unit: '',
			quantity: '',
			drug: d
		});
	}

	/** Counts what is needed again; a text it cannot read keeps the quantity. */
	function count(items: Ingredient[]) {
		for (const i of items) {
			const quantity = i.drug && compoundQuantity(i.per_unit, form.quantity, i.drug);
			if (quantity) i.quantity = quantity;
		}
	}

	const ready = $derived(
		[form.name, form.method, form.quantity, form.unit, form.dose, form.frequency].every((x) =>
			x.trim()
		) &&
			form.items.length > 0 &&
			form.items.every((i) => i.per_unit.trim() && i.quantity.trim())
	);

	function save(e: SubmitEvent) {
		e.preventDefault();
		const plain = (q: string) => q.trim().replace(',', '.');
		onsave({
			...form,
			quantity: plain(form.quantity),
			items: form.items.map((i) => ({ ...i, quantity: plain(i.quantity) }))
		});
	}
</script>

<Dialog {open} title={initial ? 'Ubah racikan' : 'Tambah racikan'} size="lg" {error} {onclose}>
	<form class="grid gap-4" onsubmit={save}>
		<div class="grid gap-4 sm:grid-cols-2">
			<Field label="Nama racikan" id="cp_name">
				<Input id="cp_name" bind:value={form.name} placeholder="Puyer batuk" />
			</Field>
			<Field label="Metode" id="cp_method">
				{#if methods.length}
					<Select id="cp_method" bind:value={form.method} onchange={chooseMethod}>
						{#each methods as m (m.name)}<option value={m.name}>{m.name}</option>{/each}
						{#if !methods.some((m) => m.name === form.method)}
							<option value={form.method}>{form.method}</option>
						{/if}
					</Select>
				{:else}
					<Input id="cp_method" bind:value={form.method} />
				{/if}
			</Field>
			<Field label="Jumlah dibuat" id="cp_quantity">
				<Input
					id="cp_quantity"
					bind:value={form.quantity}
					inputmode="decimal"
					oninput={() => count(form.items)}
				/>
			</Field>
			<Field label="Satuan" id="cp_unit"><Input id="cp_unit" bind:value={form.unit} /></Field>
			<Field label="Dosis" id="cp_dose"><Input id="cp_dose" bind:value={form.dose} /></Field>
			<Field label="Aturan pakai" id="cp_frequency">
				<Input id="cp_frequency" bind:value={form.frequency} placeholder="3 x 1, sesudah makan" />
			</Field>
			<Field label="Rute" id="cp_route">
				<Select id="cp_route" bind:value={form.route}>
					{#each routes as r (r)}<option value={r}>{t(`route.${r}`)}</option>{/each}
				</Select>
			</Field>
			<Field label="Petunjuk tambahan (opsional)" id="cp_instructions">
				<Input id="cp_instructions" bind:value={form.instructions} />
			</Field>
		</div>
		<CodeSearch inline id="cp_drug" label="Tambah bahan" {search} {pick} key={(d) => d.id}>
			{#snippet item(d)}{d.name}
				{d.strength ?? ''}
				<span class="text-muted-foreground">· {t(`drug.form.${d.form}`)}</span>{/snippet}
		</CodeSearch>
		{#each form.items as i (i.drug_id)}
			<div class="grid gap-2 rounded-lg border p-3 sm:grid-cols-[1fr_9rem_7rem_auto] sm:items-end">
				<p class="self-center text-sm font-medium">{i.drug_name}</p>
				<Field label="Per {form.unit || 'satuan'}" id="cp_per_{i.drug_id}">
					<Input
						id="cp_per_{i.drug_id}"
						bind:value={i.per_unit}
						placeholder="1/2 tablet"
						oninput={() => count([i])}
					/>
				</Field>
				<Field label="Jumlah total" id="cp_total_{i.drug_id}">
					<Input id="cp_total_{i.drug_id}" bind:value={i.quantity} inputmode="decimal" />
				</Field>
				<Button
					size="sm"
					variant="ghost"
					onclick={() => (form.items = form.items.filter((x) => x.drug_id !== i.drug_id))}
				>
					Hapus
				</Button>
			</div>
		{/each}
		<FormActions label="Simpan racikan" loading={busy} disabled={!ready} oncancel={onclose} />
	</form>
</Dialog>
