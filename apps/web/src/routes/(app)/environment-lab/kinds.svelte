<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Kinds of sample: the standard, and the limits of what is tested. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText } from '@rosela/i18n';
	import {
		Badge,
		Button,
		Card,
		Checkbox,
		DataTable,
		Dialog,
		Field,
		Input,
		Select,
		Table
	} from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import { given } from '#lib/forms.js';
	import { session } from '#lib/session.svelte.js';
	import { limitText } from './envlab.js';

	type Kind = Schemas['EnvSampleKind'];
	const facility_id = session.facilityId!;
	let rows = $state<Kind[]>([]);
	let parameters = $state<Schemas['EnvParameter'][]>([]);
	let editing = $state<string | null>(null);
	let form = $state({
		name: '',
		standard: '',
		is_active: true,
		limits: [] as { parameter_id: string; lower: string; upper: string; expected: string }[]
	});
	let adding = $state('');
	let open = $state(false);
	let failure = $state<string | null>(null);
	let busy = $state(false);

	const nameOf = (id: string) => {
		const p = parameters.find((x) => x.id === id);
		return p ? `${p.name}${p.unit ? ` (${p.unit})` : ''}` : '';
	};
	const left = $derived(
		parameters.filter((p) => p.is_active && !form.limits.some((l) => l.parameter_id === p.id))
	);

	async function load() {
		const path = { facility_id };
		const [kinds, known] = await Promise.all([
			api.GET('/api/v1/facilities/{facility_id}/env-lab/sample-kinds', { params: { path } }),
			api.GET('/api/v1/facilities/{facility_id}/env-lab/parameters', { params: { path } })
		]);
		rows = kinds.data?.items ?? [];
		parameters = known.data?.items ?? [];
		failure = kinds.data ? null : errorText(kinds.error);
	}
	$effect(() => {
		void load();
	});

	function edit(k: Kind | null) {
		editing = k?.id ?? null;
		form = {
			name: k?.name ?? '',
			standard: k?.standard ?? '',
			is_active: k?.is_active ?? true,
			limits: (k?.limits ?? []).map((l) => ({
				parameter_id: l.parameter_id,
				lower: l.lower_limit ?? '',
				upper: l.upper_limit ?? '',
				expected: l.expected ?? ''
			}))
		};
		failure = null;
		open = true;
	}

	function add() {
		if (!adding) return;
		form.limits.push({ parameter_id: adding, lower: '', upper: '', expected: '' });
		adding = '';
	}

	/** A number typed the Indonesian way, or nothing. */
	const typed = (v: string | number) => given(String(v).replace(',', '.'));

	async function save(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const body = {
			name: form.name,
			standard: given(form.standard),
			is_active: form.is_active,
			limits: form.limits.map((l) => ({
				parameter_id: l.parameter_id,
				lower_limit: typed(l.lower),
				upper_limit: typed(l.upper),
				expected: given(l.expected)
			}))
		};
		const { error } = editing
			? await api.PUT('/api/v1/facilities/{facility_id}/env-lab/sample-kinds/{sample_kind_id}', {
					params: { path: { facility_id, sample_kind_id: editing } },
					body
				})
			: await api.POST('/api/v1/facilities/{facility_id}/env-lab/sample-kinds', {
					params: { path: { facility_id } },
					body
				});
		busy = false;
		failure = error ? errorText(error) : null;
		if (failure) return;
		open = false;
		await load();
	}
</script>

{#if !open}<FormError message={failure} />{/if}
<Card>
	<div class="mb-3 flex justify-end">
		<Button onclick={() => edit(null)}>Tambah jenis sampel</Button>
	</div>
	<DataTable
		columns={['Jenis sampel', 'Acuan baku mutu', 'Parameter dan batasnya', '']}
		{rows}
		empty="Belum ada jenis sampel. Isi parameter uji dulu, lalu batasnya di sini."
	>
		{#snippet row(k)}
			<Table.Cell class="px-3 py-2 font-medium">
				{k.name}
				{#if !k.is_active}<Badge>Tidak dipakai</Badge>{/if}
			</Table.Cell>
			<Table.Cell class="px-3 py-2">{k.standard ?? '-'}</Table.Cell>
			<Table.Cell class="px-3 py-2 text-sm">
				{k.limits.map((l) => `${nameOf(l.parameter_id)}: ${limitText(l)}`).join('; ') || '-'}
			</Table.Cell>
			<Table.Cell class="px-3 py-2 text-right">
				<Button size="sm" variant="ghost" onclick={() => edit(k)}>Ubah</Button>
			</Table.Cell>
		{/snippet}
	</DataTable>
</Card>

<Dialog
	bind:open
	title={editing ? 'Ubah jenis sampel' : 'Tambah jenis sampel'}
	size="lg"
	error={failure}
>
	<form class="grid gap-4" onsubmit={save}>
		<div class="grid gap-4 sm:grid-cols-2">
			<Field label="Jenis sampel" id="name">
				<Input id="name" required maxlength={120} bind:value={form.name} />
			</Field>
			<Field label="Acuan baku mutu (opsional)" id="standard" hint="Nomor peraturan atau SNI.">
				<Input id="standard" maxlength={300} bind:value={form.standard} />
			</Field>
		</div>
		{#each form.limits as l, i (l.parameter_id)}
			<fieldset class="grid items-end gap-3 rounded-lg border p-3 sm:grid-cols-4">
				<legend class="px-1 text-sm font-semibold">{nameOf(l.parameter_id)}</legend>
				<Field label="Minimal" id={`lower${i}`}>
					<Input id={`lower${i}`} inputmode="decimal" bind:value={l.lower} />
				</Field>
				<Field label="Maksimal" id={`upper${i}`}>
					<Input id={`upper${i}`} inputmode="decimal" bind:value={l.upper} />
				</Field>
				<Field label="Atau hasil berupa kata" id={`expected${i}`}>
					<Input
						id={`expected${i}`}
						maxlength={120}
						placeholder="tidak berbau"
						bind:value={l.expected}
					/>
				</Field>
				<Button size="sm" variant="ghost" onclick={() => form.limits.splice(i, 1)}>Hapus</Button>
			</fieldset>
		{/each}
		<div class="flex flex-wrap items-end gap-3">
			<Field label="Parameter" id="adding">
				<Select id="adding" bind:value={adding}>
					<option value="">Pilih</option>
					{#each left as p (p.id)}<option value={p.id}>{p.name}</option>{/each}
				</Select>
			</Field>
			<Button variant="outline" disabled={!adding} onclick={add}>Tambah batas</Button>
			<label class="flex items-center gap-2 pb-2 text-sm">
				<Checkbox bind:checked={form.is_active} /> Dipakai
			</label>
		</div>
		<FormActions label="Simpan" loading={busy} oncancel={() => (open = false)} />
	</form>
</Dialog>
