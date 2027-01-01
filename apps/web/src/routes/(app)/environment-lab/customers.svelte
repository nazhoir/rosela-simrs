<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Who brings samples. -->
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
		Table
	} from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import { given } from '#lib/forms.js';
	import { session } from '#lib/session.svelte.js';

	const facility_id = session.facilityId!;
	const blank = {
		name: '',
		business: '',
		address: '',
		phone: '',
		contact: '',
		is_active: true
	};
	let rows = $state<Schemas['EnvCustomer'][]>([]);
	let editing = $state<string | null>(null);
	let form = $state({ ...blank });
	let open = $state(false);
	let failure = $state<string | null>(null);
	let busy = $state(false);

	async function load() {
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/env-lab/customers', {
			params: { path: { facility_id } }
		});
		rows = data?.items ?? [];
		failure = data ? null : errorText(error);
	}
	$effect(() => {
		void load();
	});

	function edit(c: Schemas['EnvCustomer'] | null) {
		editing = c?.id ?? null;
		form = {
			name: c?.name ?? '',
			business: c?.business ?? '',
			address: c?.address ?? '',
			phone: c?.phone ?? '',
			contact: c?.contact ?? '',
			is_active: c?.is_active ?? true
		};
		failure = null;
		open = true;
	}

	async function save(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const body = {
			name: form.name,
			business: given(form.business),
			address: given(form.address),
			phone: given(form.phone),
			contact: given(form.contact),
			is_active: form.is_active
		};
		const { error } = editing
			? await api.PUT('/api/v1/facilities/{facility_id}/env-lab/customers/{customer_id}', {
					params: { path: { facility_id, customer_id: editing } },
					body
				})
			: await api.POST('/api/v1/facilities/{facility_id}/env-lab/customers', {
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
		<Button onclick={() => edit(null)}>Tambah pelanggan</Button>
	</div>
	<DataTable
		columns={['Nama', 'Kegiatan', 'Alamat', 'Kontak', '']}
		{rows}
		empty="Belum ada pelanggan."
	>
		{#snippet row(c)}
			<Table.Cell class="px-3 py-2 font-medium">
				{c.name}
				{#if !c.is_active}<Badge>Tidak aktif</Badge>{/if}
			</Table.Cell>
			<Table.Cell class="px-3 py-2">{c.business ?? '-'}</Table.Cell>
			<Table.Cell class="px-3 py-2">{c.address ?? '-'}</Table.Cell>
			<Table.Cell class="px-3 py-2">{[c.contact, c.phone].filter(Boolean).join(' · ')}</Table.Cell>
			<Table.Cell class="px-3 py-2 text-right">
				<Button size="sm" variant="ghost" onclick={() => edit(c)}>Ubah</Button>
			</Table.Cell>
		{/snippet}
	</DataTable>
</Card>

<Dialog bind:open title={editing ? 'Ubah pelanggan' : 'Tambah pelanggan'} error={failure}>
	<form class="grid gap-4 sm:grid-cols-2" onsubmit={save}>
		<Field label="Nama pelanggan" id="name">
			<Input id="name" required maxlength={200} bind:value={form.name} />
		</Field>
		<Field label="Kegiatan usaha (opsional)" id="business">
			<Input id="business" maxlength={120} bind:value={form.business} />
		</Field>
		<Field label="Alamat (opsional)" id="address">
			<Input id="address" maxlength={300} bind:value={form.address} />
		</Field>
		<Field label="Nomor telepon (opsional)" id="phone">
			<Input id="phone" inputmode="tel" maxlength={30} bind:value={form.phone} />
		</Field>
		<Field label="Orang yang dihubungi (opsional)" id="contact">
			<Input id="contact" maxlength={120} bind:value={form.contact} />
		</Field>
		<label class="flex items-center gap-2 self-end pb-2 text-sm">
			<Checkbox bind:checked={form.is_active} /> Aktif
		</label>
		<div class="sm:col-span-2">
			<FormActions label="Simpan" loading={busy} oncancel={() => (open = false)} />
		</div>
	</form>
</Dialog>
