<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Takes a sample in, or corrects one that nobody decided on yet. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText } from '@rosela/i18n';
	import { Dialog, Field, Input, Select, Textarea } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import { given } from '#lib/forms.js';
	import { today } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';

	let {
		current = null,
		onclose,
		saved
	}: {
		current?: Schemas['EnvSample'] | null;
		onclose: () => void;
		saved: (d: Schemas['EnvSampleDetail']) => void;
	} = $props();

	const facility_id = session.facilityId!;
	let customers = $state<Schemas['EnvCustomer'][]>([]);
	let kinds = $state<Schemas['EnvSampleKind'][]>([]);
	// svelte-ignore state_referenced_locally
	let form = $state({
		customer_id: current?.customer_id ?? '',
		sample_kind_id: current?.sample_kind_id ?? '',
		received_on: current?.received_on ?? today(),
		sampled_on: current?.sampled_on ?? '',
		sampled_by: current?.sampled_by ?? '',
		location: current?.location ?? '',
		description: current?.description ?? '',
		quantity: current?.quantity ?? '',
		container: current?.container ?? '',
		condition: current?.condition ?? '',
		note: current?.note ?? ''
	});
	let failure = $state<string | null>(null);
	let busy = $state(false);

	$effect(() => {
		const params = { path: { facility_id } };
		api
			.GET('/api/v1/facilities/{facility_id}/env-lab/customers', { params })
			.then(({ data }) => (customers = data?.items.filter((c) => c.is_active) ?? []));
		api
			.GET('/api/v1/facilities/{facility_id}/env-lab/sample-kinds', { params })
			.then(({ data }) => (kinds = data?.items.filter((k) => k.is_active) ?? []));
	});

	async function save(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const body = {
			customer_id: form.customer_id,
			sample_kind_id: form.sample_kind_id,
			received_on: form.received_on,
			sampled_on: form.sampled_on || undefined,
			sampled_by: given(form.sampled_by),
			location: given(form.location),
			description: given(form.description),
			quantity: given(form.quantity),
			container: given(form.container),
			condition: given(form.condition),
			note: given(form.note)
		};
		const { data, error } = current
			? await api.PUT('/api/v1/facilities/{facility_id}/env-lab/samples/{sample_id}', {
					params: { path: { facility_id, sample_id: current.id } },
					body
				})
			: await api.POST('/api/v1/facilities/{facility_id}/env-lab/samples', {
					params: { path: { facility_id } },
					body
				});
		busy = false;
		if (data) {
			saved(data);
			onclose();
		} else failure = errorText(error);
	}
</script>

<Dialog open title={current ? 'Ubah sampel' : 'Terima sampel'} size="lg" error={failure} {onclose}>
	<form class="grid gap-4 sm:grid-cols-2" onsubmit={save}>
		<Field label="Pelanggan" id="customer_id">
			<Select id="customer_id" required bind:value={form.customer_id}>
				<option value="" disabled>Pilih</option>
				{#each customers as c (c.id)}<option value={c.id}>{c.name}</option>{/each}
			</Select>
		</Field>
		<Field label="Jenis sampel" id="sample_kind_id">
			<Select id="sample_kind_id" required bind:value={form.sample_kind_id}>
				<option value="" disabled>Pilih</option>
				{#each kinds as k (k.id)}<option value={k.id}>{k.name}</option>{/each}
			</Select>
		</Field>
		<Field label="Tanggal diterima" id="received_on">
			<Input id="received_on" type="date" required max={today()} bind:value={form.received_on} />
		</Field>
		<Field label="Tanggal pengambilan (opsional)" id="sampled_on">
			<Input id="sampled_on" type="date" max={form.received_on} bind:value={form.sampled_on} />
		</Field>
		<Field label="Diambil oleh (opsional)" id="sampled_by">
			<Input id="sampled_by" maxlength={120} bind:value={form.sampled_by} />
		</Field>
		<Field label="Lokasi pengambilan (opsional)" id="location">
			<Input id="location" maxlength={200} bind:value={form.location} />
		</Field>
		<Field label="Uraian sampel (opsional)" id="description">
			<Input id="description" maxlength={300} bind:value={form.description} />
		</Field>
		<Field label="Jumlah dan volume (opsional)" id="quantity">
			<Input
				id="quantity"
				maxlength={60}
				placeholder="2 botol, masing-masing 1 L"
				bind:value={form.quantity}
			/>
		</Field>
		<Field label="Wadah (opsional)" id="container">
			<Input id="container" maxlength={120} bind:value={form.container} />
		</Field>
		<Field label="Kondisi wadah (opsional)" id="condition">
			<Input id="condition" maxlength={120} bind:value={form.condition} />
		</Field>
		<div class="sm:col-span-2">
			<Field label="Catatan (opsional)" id="note">
				<Textarea id="note" rows={2} maxlength={500} bind:value={form.note} />
			</Field>
		</div>
		<div class="sm:col-span-2">
			<FormActions label="Simpan" loading={busy} oncancel={onclose} />
		</div>
	</form>
</Dialog>
