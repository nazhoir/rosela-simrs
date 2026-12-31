<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The course of a patient's care on one sheet: allergies, and what was
     found, done and prescribed at each visit. Opening it is recorded in the
     audit log. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
	import { Button, Card, Checkbox, Label, Table } from '@rosela/ui';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { api } from '#lib/api.js';
	import FormError from '#lib/components/form-error.svelte';
	import Letterhead from '#lib/components/letterhead.svelte';
	import { formatDate } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';

	const facility_id = session.facilityId!;
	const patient_id = $derived(page.params.id!);
	let data = $state<Schemas['PatientOverview'] | null>(null);
	let failure = $state<string | null>(null);
	let withStays = $state(true);
	const visits = $derived((data?.visits ?? []).filter((v) => withStays || !v.inpatient));

	$effect(() => {
		api
			.GET('/api/v1/facilities/{facility_id}/patients/{patient_id}/overview', {
				params: { path: { facility_id, patient_id } }
			})
			.then((res) => {
				if (res.data) data = res.data;
				else failure = errorText(res.error);
			});
	});
</script>

<div class="flex flex-wrap items-end justify-between gap-3 print:hidden">
	<div class="grid gap-1">
		<a
			class="text-sm text-primary underline"
			href={resolve('/(app)/patients/[id]', { id: patient_id })}
		>
			Kembali ke pasien
		</a>
		<h1 class="text-2xl font-extrabold">Ringkasan riwayat pasien</h1>
	</div>
	<div class="flex items-center gap-4">
		<Label class="font-normal"><Checkbox bind:checked={withStays} /> Termasuk rawat inap</Label>
		<Button onclick={() => window.print()} disabled={!data}>Cetak</Button>
	</div>
</div>

<FormError message={failure} />

{#if data}
	<Card class="print:border-0 print:shadow-none" contentClass="grid gap-4 text-sm">
		<Letterhead />
		<h2 class="text-center font-heading text-lg font-bold uppercase">Ringkasan riwayat pasien</h2>
		<dl class="grid gap-x-6 gap-y-1 sm:grid-cols-2 print:grid-cols-2">
			<div>
				<dt class="inline text-muted-foreground">Nama:</dt>
				{data.patient.full_name}
			</div>
			<div>
				<dt class="inline text-muted-foreground">No. RM:</dt>
				{data.patient.mrn}
			</div>
			<div>
				<dt class="inline text-muted-foreground">Tanggal lahir:</dt>
				{formatDate(data.patient.birth_date)}
			</div>
			<div>
				<dt class="inline text-muted-foreground">Jenis kelamin:</dt>
				{t(`sex.${data.patient.sex}`)}
			</div>
		</dl>
		<p>
			<strong>Alergi:</strong>
			{data.allergies
				.map((a) => (a.reaction ? `${a.substance} (${a.reaction})` : a.substance))
				.join(', ') || 'tidak ada yang dicatat'}
		</p>
		<div class="overflow-x-auto">
			<Table.Root class="w-full text-sm">
				<Table.Header>
					<Table.Row>
						{#each ['Kunjungan', 'Diagnosis', 'Tindakan', 'Obat'] as h (h)}
							<Table.Head class="px-2 py-1">{h}</Table.Head>
						{/each}
					</Table.Row>
				</Table.Header>
				<Table.Body>
					{#each visits as v (v.visit_id)}
						<Table.Row class="break-inside-avoid border-t align-top">
							<Table.Cell class="px-2 py-1.5 align-top">
								{formatDate(v.visit_date)}
								<span class="block text-xs text-muted-foreground">{v.unit_name}</span>
								<span class="block text-xs text-muted-foreground">{v.practitioner_name ?? ''}</span>
							</Table.Cell>
							{#each [v.diagnoses, v.procedures, v.drugs] as list, n (n)}
								<Table.Cell class="px-2 py-1.5 align-top whitespace-normal">
									{#each list as line, i (i)}<p>{line}</p>{:else}-{/each}
								</Table.Cell>
							{/each}
						</Table.Row>
					{:else}
						<Table.Row>
							<Table.Cell colspan={4} class="px-2 py-3 text-muted-foreground">
								Belum ada kunjungan yang selesai.
							</Table.Cell>
						</Table.Row>
					{/each}
				</Table.Body>
			</Table.Root>
		</div>
	</Card>
{/if}
