<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Referrals that other facilities send here through Sisrute. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText } from '@rosela/i18n';
	import { Button, Card, DataTable, Dialog, Field, Input, Table } from '@rosela/ui';
	import { resolve } from '$app/paths';
	import { api } from '#lib/api.js';
	import Facts from '#lib/components/facts.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import { today } from '#lib/format.js';
	import { given } from '#lib/forms.js';
	import { session } from '#lib/session.svelte.js';
	import SisruteOfficer, { type Officer } from './sisrute-officer.svelte';

	const facility_id = session.facilityId!;
	let day = $state(today());
	let items = $state<Schemas['SisruteIncoming'][]>([]);
	let opened = $state<Schemas['SisruteIncoming'] | null>(null);
	let answering = $state<Schemas['SisruteIncoming'] | null>(null);
	let failure = $state<string | null>(null);
	let busy = $state(false);

	async function load() {
		busy = true;
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/sisrute/incoming', {
			params: { path: { facility_id }, query: { day } }
		});
		busy = false;
		items = data?.items ?? [];
		failure = error ? errorText(error) : null;
	}
	$effect(() => {
		void day;
		void load();
	});

	async function answer(o: Officer) {
		const { error } = await api.POST('/api/v1/facilities/{facility_id}/sisrute/answers', {
			params: { path: { facility_id } },
			body: { ...o, note: given(o.note), number: answering!.number }
		});
		if (error) return errorText(error);
		await load();
		return null;
	}
</script>

<Card contentClass="grid gap-3">
	<div class="flex flex-wrap items-end justify-between gap-3">
		<Field label="Tanggal rujukan" id="incoming-day">
			<Input id="incoming-day" type="date" bind:value={day} />
		</Field>
		<Button variant="outline" loading={busy} onclick={load}>Muat ulang</Button>
	</div>
	<FormError message={failure} />
	<DataTable
		columns={['Pasien', 'Dari', 'Diagnosis', 'Status', '']}
		rows={items}
		empty="Belum ada rujukan masuk pada tanggal ini."
	>
		{#snippet row(r)}
			<Table.Cell class="px-3 py-2">
				{r.patient_name}
				<span class="block text-xs text-muted-foreground">
					{r.mrn ? `No. RM ${r.mrn}` : 'Belum terdaftar di sini'}
				</span>
			</Table.Cell>
			<Table.Cell class="px-3 py-2">
				{r.from_facility}
				<span class="block font-mono text-xs text-muted-foreground">{r.number}</span>
			</Table.Cell>
			<Table.Cell class="px-3 py-2">
				{r.diagnosis}
				<span class="block text-xs text-muted-foreground">{r.reason}</span>
			</Table.Cell>
			<Table.Cell class="px-3 py-2">{r.status}</Table.Cell>
			<Table.Cell class="px-3 py-2 text-right">
				<Button size="sm" variant="ghost" onclick={() => (opened = r)}>Lihat</Button>
				<Button size="sm" variant="outline" onclick={() => (answering = r)}>Jawab</Button>
			</Table.Cell>
		{/snippet}
	</DataTable>
</Card>

<Dialog
	open={!!opened}
	title={opened?.patient_name ?? ''}
	description={opened
		? `${opened.kind} dari ${opened.from_facility}, ${opened.sent_at}`
		: undefined}
	size="lg"
	onclose={() => (opened = null)}
>
	{#if opened}
		<div class="grid gap-4">
			<Facts
				items={[
					['NIK', opened.nik],
					['No. kartu JKN', opened.card_number],
					['Tanggal lahir', opened.birth_date],
					['Jenis kelamin', opened.sex],
					['Alamat', opened.address],
					['Telepon', opened.phone],
					['Diagnosis', opened.diagnosis],
					['Alasan dirujuk', opened.reason],
					['Kesadaran', opened.consciousness],
					['Tekanan darah', opened.blood_pressure],
					['Nadi', opened.pulse],
					['Suhu', opened.temperature],
					['Pernapasan', opened.respiration],
					['Nyeri', opened.pain],
					['Keadaan umum', opened.general_condition],
					['Alergi', opened.allergy],
					['Anamnesis dan pemeriksaan fisik', opened.findings],
					['Laboratorium', opened.laboratory],
					['Radiologi', opened.radiology],
					['Terapi atau tindakan', opened.treatment]
				]}
			/>
			<div class="flex justify-end gap-2">
				{#if opened.patient_id}
					<Button
						variant="outline"
						href={resolve('/(app)/patients/[id]', { id: opened.patient_id })}
					>
						Buka data pasien
					</Button>
				{/if}
				<Button
					onclick={() => {
						answering = opened;
						opened = null;
					}}
				>
					Jawab
				</Button>
			</div>
		</div>
	{/if}
</Dialog>

{#if answering}
	<SisruteOfficer
		title="Jawab rujukan {answering.number}"
		description="{answering.patient_name} dari {answering.from_facility}. Jawaban langsung terlihat di fasilitas itu."
		label="Kirim jawaban"
		answers
		act={answer}
		onclose={() => (answering = null)}
	/>
{/if}
