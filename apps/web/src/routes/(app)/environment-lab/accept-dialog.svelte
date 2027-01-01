<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Accepts a sample: what it is tested for, by whom and by when. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatRupiah } from '@rosela/i18n';
	import { Checkbox, Dialog, Field, Input, Select } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import { toggle } from '#lib/forms.js';
	import { session } from '#lib/session.svelte.js';
	import { categoryText, limitText } from './envlab.js';

	let {
		sample,
		onclose,
		saved
	}: {
		sample: Schemas['EnvSample'];
		onclose: () => void;
		saved: (d: Schemas['EnvSampleDetail']) => void;
	} = $props();

	const facility_id = session.facilityId!;
	let kind = $state<Schemas['EnvSampleKind'] | null>(null);
	let parameters = $state<Schemas['EnvParameter'][]>([]);
	let employees = $state<Schemas['Employee'][]>([]);
	let chosen = $state<string[]>([]);
	let analyst_id = $state('');
	let due_on = $state('');
	let failure = $state<string | null>(null);
	let busy = $state(false);

	$effect(() => {
		const params = { path: { facility_id } };
		const id = sample.sample_kind_id;
		Promise.all([
			api.GET('/api/v1/facilities/{facility_id}/env-lab/sample-kinds', { params }),
			api.GET('/api/v1/facilities/{facility_id}/env-lab/parameters', { params }),
			api.GET('/api/v1/facilities/{facility_id}/employees', { params })
		]).then(([kinds, known, people]) => {
			kind = kinds.data?.items.find((k) => k.id === id) ?? null;
			parameters = known.data?.items.filter((p) => p.is_active) ?? [];
			employees = people.data?.items.filter((e) => e.is_active) ?? [];
			// What this kind of sample is usually tested for.
			const usual = new Set(kind?.limits.map((l) => l.parameter_id));
			chosen = parameters.filter((p) => usual.has(p.id)).map((p) => p.id);
		});
	});

	const total = $derived(
		parameters.filter((p) => chosen.includes(p.id)).reduce((s, p) => s + Number(p.price), 0)
	);
	const limitOf = (id: string) => {
		const l = kind?.limits.find((x) => x.parameter_id === id);
		return l ? limitText(l) : 'tanpa baku mutu';
	};

	async function save(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const { data, error } = await api.POST(
			'/api/v1/facilities/{facility_id}/env-lab/samples/{sample_id}/accept',
			{
				params: { path: { facility_id, sample_id: sample.id } },
				body: {
					parameter_ids: chosen,
					analyst_id: analyst_id || undefined,
					due_on: due_on || undefined
				}
			}
		);
		busy = false;
		if (data) {
			saved(data);
			onclose();
		} else failure = errorText(error);
	}
</script>

<Dialog
	open
	title="Terima untuk diuji"
	description={`${sample.number}, ${sample.sample_kind}. Batas dan harga dikunci saat disimpan.`}
	size="lg"
	error={failure}
	{onclose}
>
	<form class="grid gap-4" onsubmit={save}>
		<fieldset class="grid gap-2 rounded-lg border p-3">
			<legend class="px-1 text-sm font-semibold">Parameter yang diuji</legend>
			{#each parameters as p (p.id)}
				<label class="flex flex-wrap items-center gap-2 text-sm">
					<Checkbox
						checked={chosen.includes(p.id)}
						onCheckedChange={(on) => (chosen = toggle(chosen, p.id, on === true))}
					/>
					{p.name}
					<span class="text-muted-foreground">
						{categoryText(p.category)}, {limitOf(p.id)}, {formatRupiah(p.price)}
					</span>
				</label>
			{:else}
				<p class="text-sm">Belum ada parameter uji.</p>
			{/each}
			<p class="text-sm">
				{chosen.length} parameter, <strong>{formatRupiah(String(total))}</strong>
			</p>
		</fieldset>
		<div class="grid gap-4 sm:grid-cols-2">
			<Field label="Analis (opsional)" id="analyst_id">
				<Select id="analyst_id" bind:value={analyst_id}>
					<option value="">Belum ditentukan</option>
					{#each employees as e (e.id)}<option value={e.id}>{e.full_name}</option>{/each}
				</Select>
			</Field>
			<Field label="Target selesai (opsional)" id="due_on">
				<Input id="due_on" type="date" min={sample.received_on} bind:value={due_on} />
			</Field>
		</div>
		<FormActions
			label="Terima sampel"
			loading={busy}
			disabled={!chosen.length}
			oncancel={onclose}
		/>
	</form>
</Dialog>
