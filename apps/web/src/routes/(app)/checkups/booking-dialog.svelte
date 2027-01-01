<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Books a check-up for the people of a company, or adds people to one. The
     list is pasted from the company's spreadsheet. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText } from '@rosela/i18n';
	import { Dialog, Field, Input, Select, Textarea } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import { given } from '#lib/forms.js';
	import { today } from '#lib/format.js';
	import { activeUnits } from '#lib/reference.js';
	import { session } from '#lib/session.svelte.js';
	import { readPeople } from './people.js';

	let {
		checkup,
		onclose,
		onsaved
	}: {
		/** The booking to add people to, or null for a new one. */
		checkup: Schemas['Checkup'] | null;
		onclose: () => void;
		onsaved: (k: Schemas['CheckupDetail']) => void;
	} = $props();

	const facility_id = session.facilityId!;
	let guarantors = $state<Schemas['Guarantor'][]>([]);
	let units = $state<Schemas['Unit'][]>([]);
	let form = $state({ guarantor_id: '', unit_id: '', day: today(), note: '', list: '' });
	let failure = $state<string | null>(null);
	let busy = $state(false);
	const people = $derived(readPeople(form.list));

	$effect(() => {
		if (checkup) return;
		void api
			.GET('/api/v1/facilities/{facility_id}/guarantors', { params: { path: { facility_id } } })
			.then(({ data, error }) => {
				guarantors = (data?.items ?? []).filter((g) => g.is_active);
				if (error) failure = errorText(error);
			});
		void activeUnits(facility_id, 'outpatient').then((r) => (units = r.units));
	});

	async function save(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const { data, error } = checkup
			? await api.POST('/api/v1/facilities/{facility_id}/checkups/{checkup_id}/people', {
					params: { path: { facility_id, checkup_id: checkup.id } },
					body: { people }
				})
			: await api.POST('/api/v1/facilities/{facility_id}/checkups', {
					params: { path: { facility_id } },
					body: {
						guarantor_id: form.guarantor_id,
						unit_id: form.unit_id,
						day: form.day,
						note: given(form.note),
						people
					}
				});
		busy = false;
		if (data) onsaved(data);
		else failure = errorText(error);
	}
</script>

<Dialog
	open
	title={checkup ? `Tambah peserta ${checkup.number}` : 'Pesan MCU'}
	size="lg"
	error={failure}
	{onclose}
>
	<form class="grid gap-4" onsubmit={save}>
		{#if !checkup}
			<div class="grid gap-4 sm:grid-cols-2">
				<Field label="Perusahaan" id="checkup-company" hint="Ditambah di Piutang, bagian penjamin.">
					<Select id="checkup-company" bind:value={form.guarantor_id} required>
						<option value="">Pilih perusahaan</option>
						{#each guarantors as g (g.id)}<option value={g.id}>{g.name}</option>{/each}
					</Select>
				</Field>
				<Field label="Poli" id="checkup-unit">
					<Select id="checkup-unit" bind:value={form.unit_id} required>
						<option value="">Pilih poli</option>
						{#each units as u (u.id)}<option value={u.id}>{u.name}</option>{/each}
					</Select>
				</Field>
				<Field label="Tanggal" id="checkup-day">
					<Input id="checkup-day" type="date" bind:value={form.day} min={today()} required />
				</Field>
				<Field label="Paket atau catatan" id="checkup-note">
					<Input id="checkup-note" bind:value={form.note} autocomplete="off" />
				</Field>
			</div>
		{/if}
		<Field
			label="Daftar peserta"
			id="checkup-people"
			hint="Satu orang per baris: nama, nomor HP, nomor pegawai. Bisa ditempel dari Excel. Dua kolom terakhir boleh kosong."
		>
			<Textarea
				id="checkup-people"
				rows={8}
				bind:value={form.list}
				placeholder="Pegawai Contoh, 081200000000, P-001"
			/>
		</Field>
		<p class="text-sm text-muted-foreground">{people.length} orang terbaca.</p>
		<FormActions
			label={checkup ? 'Tambah peserta' : 'Simpan pemesanan'}
			loading={busy}
			disabled={people.length === 0}
			oncancel={onclose}
		/>
	</form>
</Dialog>
