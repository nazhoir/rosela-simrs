<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Where the folder of a patient is kept, and why one is held. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
	import {
		Badge,
		Button,
		Card,
		Checkbox,
		DataTable,
		Dialog,
		Field,
		Input,
		Table,
		Textarea
	} from '@rosela/ui';
	import { onMount } from 'svelte';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import { given } from '#lib/forms.js';
	import { formatDate } from '#lib/format.js';
	import { listenForScans } from '#lib/scanner.js';
	import { session } from '#lib/session.svelte.js';

	type Folder = Schemas['RecordFolder'];
	const facility_id = session.facilityId!;
	const manages = session.can('filing.folder.manage');
	const retains = session.can('filing.retention.manage');
	let q = $state('');
	let asked = $state(false);
	let rows = $state<Folder[]>([]);
	let editing = $state<Folder | null>(null);
	let form = $state({ is_active: true, place: '', hold_reason: '' });
	let failure = $state<string | null>(null);
	let busy = $state(false);

	async function load() {
		const { data, error } = await api.GET(
			'/api/v1/facilities/{facility_id}/paper-records/folders',
			{ params: { path: { facility_id }, query: { q } } }
		);
		rows = data?.items ?? [];
		asked = true;
		failure = data ? null : errorText(error);
	}
	onMount(() =>
		listenForScans((text) => {
			q = text;
			void load();
		})
	);

	function search(e: SubmitEvent) {
		e.preventDefault();
		void load();
	}

	function edit(f: Folder) {
		form = {
			is_active: f.status !== 'inactive',
			place: f.place ?? '',
			hold_reason: f.hold_reason ?? ''
		};
		failure = null;
		editing = f;
	}

	async function save(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const { data, error } = await api.PUT(
			'/api/v1/facilities/{facility_id}/paper-records/folders/{patient_id}',
			{
				params: { path: { facility_id, patient_id: editing!.patient_id } },
				body: {
					is_active: form.is_active,
					place: given(form.place),
					hold_reason: given(form.hold_reason)
				}
			}
		);
		busy = false;
		failure = data ? null : errorText(error);
		if (!data) return;
		rows = rows.map((r) => (r.patient_id === data.patient_id ? data : r));
		editing = null;
	}
</script>

{#if !editing}<FormError message={failure} />{/if}
<Card>
	<form class="mb-3 flex flex-wrap items-end gap-3" onsubmit={search}>
		<Field label="Nama, No. RM atau rak" id="q" hint="Atau pindai kartu pasien.">
			<Input id="q" required bind:value={q} />
		</Field>
		<Button type="submit">Cari</Button>
	</form>
	<DataTable
		columns={['Pasien', 'Status', 'Rak', 'Posisi', 'Kunjungan terakhir', '']}
		{rows}
		empty={asked ? 'Tidak ada pasien yang cocok.' : 'Cari pasien atau rak dulu.'}
	>
		{#snippet row(f)}
			<Table.Cell class="px-3 py-2">
				<p class="font-medium">{f.full_name}</p>
				<p class="text-xs text-muted-foreground">{f.mrn}, lahir {formatDate(f.birth_date)}</p>
			</Table.Cell>
			<Table.Cell class="px-3 py-2 whitespace-normal">
				{#if f.status}
					<Badge tone={f.status === 'active' ? 'success' : 'neutral'}>
						{t(`filing.status.${f.status}`)}
					</Badge>
				{:else}
					<span class="text-muted-foreground">Belum punya berkas</span>
				{/if}
				{#if f.hold_reason}<p class="text-xs">Ditahan: {f.hold_reason}</p>{/if}
			</Table.Cell>
			<Table.Cell class="px-3 py-2 whitespace-normal">{f.place ?? '-'}</Table.Cell>
			<Table.Cell class="px-3 py-2 whitespace-normal">
				{#if f.borrower}
					Dipinjam {f.borrower}
				{:else if f.away_to}
					Di {f.away_to}
				{:else if f.status && f.status !== 'destroyed'}
					Di rak
				{:else}
					-
				{/if}
			</Table.Cell>
			<Table.Cell class="px-3 py-2">{formatDate(f.last_visit)}</Table.Cell>
			<Table.Cell class="px-3 py-2 text-right">
				{#if manages}
					<Button size="sm" variant="outline" onclick={() => edit(f)}>
						{!f.status ? 'Daftarkan' : f.status === 'destroyed' ? 'Buat berkas baru' : 'Ubah'}
					</Button>
				{/if}
			</Table.Cell>
		{/snippet}
	</DataTable>
</Card>

{#if editing}
	<Dialog
		open
		title={`Berkas ${editing.full_name}`}
		description={editing.mrn}
		error={failure}
		onclose={() => (editing = null)}
	>
		<form class="grid gap-4" onsubmit={save}>
			<Field label="Ruang, lemari atau rak (opsional)" id="place">
				<Input id="place" maxlength={200} bind:value={form.place} />
			</Field>
			{#if retains}
				<label class="flex items-center gap-2 text-sm">
					<Checkbox bind:checked={form.is_active} /> Berkas aktif
				</label>
				<Field
					label="Alasan ditahan (opsional)"
					id="hold_reason"
					hint="Misalnya perkara hukum. Berkas yang ditahan tidak bisa dimusnahkan."
				>
					<Textarea id="hold_reason" rows={2} maxlength={500} bind:value={form.hold_reason} />
				</Field>
			{/if}
			<FormActions label="Simpan" loading={busy} oncancel={() => (editing = null)} />
		</form>
	</Dialog>
{/if}
