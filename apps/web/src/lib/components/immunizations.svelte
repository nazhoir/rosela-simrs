<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The immunisations of a patient, given here or copied from a card. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
	import {
		Button,
		Card,
		Checkbox,
		DataTable,
		Dialog,
		Field,
		Input,
		Label,
		Select,
		Table
	} from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import ReasonDialog from '#lib/components/reason-dialog.svelte';
	import { given } from '#lib/forms.js';
	import { formatDate, readNumber, today } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';

	let { patientId }: { patientId: string } = $props();
	const facility_id = session.facilityId!;
	const canWrite = session.can('emr.immunization.write');
	const empty = {
		vaccine: '',
		given_on: today(),
		dose_number: '',
		batch_no: '',
		site: '',
		elsewhere: false,
		given_by: '',
		reaction: '',
		expires_on: '',
		programme: '' as Schemas['VaccineProgramme'] | ''
	};
	const programmes: Schemas['VaccineProgramme'][] = [
		'basic',
		'toddler',
		'school',
		'women',
		'additional',
		'special',
		'elective'
	];
	let items = $state<Schemas['Immunization'][]>([]);
	let vaccines = $state<string[]>([]);
	let form = $state({ ...empty });
	let adding = $state(false);
	let removing = $state<Schemas['Immunization'] | null>(null);
	let failure = $state<string | null>(null);
	let busy = $state(false);

	async function load() {
		const { data, error } = await api.GET(
			'/api/v1/facilities/{facility_id}/patients/{patient_id}/immunizations',
			{ params: { path: { facility_id, patient_id: patientId } } }
		);
		failure = error ? errorText(error) : null;
		if (data) items = data.items;
	}
	$effect(() => {
		void patientId;
		void load();
	});

	async function start() {
		form = { ...empty };
		failure = null;
		adding = true;
		if (!vaccines.length) {
			const { data } = await api.GET('/api/v1/facilities/{facility_id}/vaccines', {
				params: { path: { facility_id } }
			});
			vaccines = data?.items ?? [];
		}
	}

	async function save(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const { data, error } = await api.POST(
			'/api/v1/facilities/{facility_id}/patients/{patient_id}/immunizations',
			{
				params: { path: { facility_id, patient_id: patientId } },
				body: {
					vaccine: form.vaccine,
					given_on: form.given_on,
					dose_number: readNumber(form.dose_number),
					batch_no: given(form.batch_no),
					site: given(form.site),
					elsewhere: form.elsewhere,
					given_by: given(form.given_by),
					reaction: given(form.reaction),
					expires_on: given(form.expires_on),
					programme: form.programme || undefined
				}
			}
		);
		busy = false;
		if (data) {
			items = data.items;
			adding = false;
		} else failure = errorText(error);
	}

	async function remove(reason: string) {
		const { error } = await api.POST(
			'/api/v1/facilities/{facility_id}/immunizations/{immunization_id}/remove',
			{ params: { path: { facility_id, immunization_id: removing!.id } }, body: { reason } }
		);
		if (error) return errorText(error);
		await load();
		return null;
	}
</script>

<Card title="Imunisasi" contentClass="grid gap-3">
	<FormError message={adding ? null : failure} />
	<DataTable
		columns={['Tanggal', 'Vaksin', 'Dosis', 'Batch dan lokasi', 'Pemberi', '']}
		rows={items}
		empty="Belum ada imunisasi yang dicatat."
	>
		{#snippet row(i)}
			<Table.Cell class="px-3 py-2">{formatDate(i.given_on)}</Table.Cell>
			<Table.Cell class="px-3 py-2">
				{i.vaccine}
				{#if i.reaction}
					<span class="block text-xs text-destructive">Reaksi: {i.reaction}</span>
				{/if}
			</Table.Cell>
			<Table.Cell class="px-3 py-2">{i.dose_number ?? '-'}</Table.Cell>
			<Table.Cell class="px-3 py-2">
				{[i.batch_no, i.site].filter(Boolean).join(' · ') || '-'}
			</Table.Cell>
			<Table.Cell class="px-3 py-2">
				{i.given_by ?? (i.elsewhere ? 'Fasilitas lain' : i.recorded_by_name)}
			</Table.Cell>
			<Table.Cell class="px-3 py-2 text-right">
				{#if canWrite}
					<Button size="sm" variant="ghost" onclick={() => (removing = i)}>Hapus</Button>
				{/if}
			</Table.Cell>
		{/snippet}
	</DataTable>
	{#if canWrite}
		<div><Button size="sm" variant="outline" onclick={start}>Catat imunisasi</Button></div>
	{/if}
</Card>

<Dialog bind:open={adding} title="Catat imunisasi" size="lg" error={failure}>
	<form class="grid gap-4" onsubmit={save}>
		<div class="grid gap-3 sm:grid-cols-2">
			<Field label="Vaksin" id="vaccine">
				<Input
					id="vaccine"
					list="vaccines"
					autocomplete="off"
					maxlength={100}
					bind:value={form.vaccine}
				/>
				<datalist id="vaccines">
					{#each vaccines as v (v)}<option value={v}></option>{/each}
				</datalist>
			</Field>
			<Field label="Tanggal" id="given_on">
				<Input id="given_on" type="date" max={today()} bind:value={form.given_on} />
			</Field>
			<Field label="Dosis ke (opsional)" id="dose_number">
				<Input id="dose_number" inputmode="numeric" bind:value={form.dose_number} />
			</Field>
			<Field label="Nomor batch (opsional)" id="batch_no">
				<Input id="batch_no" maxlength={50} bind:value={form.batch_no} />
			</Field>
			<Field label="Kedaluwarsa (opsional)" id="expires_on">
				<Input id="expires_on" type="date" bind:value={form.expires_on} />
			</Field>
			<Field label="Program (opsional)" id="programme">
				<Select id="programme" bind:value={form.programme}>
					<option value="">Tidak dicatat</option>
					{#each programmes as x (x)}<option value={x}>{t(`vaccine.programme.${x}`)}</option>{/each}
				</Select>
			</Field>
			<Field label="Lokasi suntikan (opsional)" id="vaccine-site">
				<Input id="vaccine-site" maxlength={100} bind:value={form.site} />
			</Field>
			<Field label="Pemberi (opsional)" id="given_by">
				<Input id="given_by" maxlength={200} bind:value={form.given_by} />
			</Field>
		</div>
		<Label class="font-normal">
			<Checkbox bind:checked={form.elsewhere} /> Diberikan di tempat lain, disalin dari kartu
		</Label>
		<Field label="Reaksi (opsional)" id="vaccine-reaction">
			<Input id="vaccine-reaction" maxlength={500} bind:value={form.reaction} />
		</Field>
		<FormActions
			loading={busy}
			disabled={!form.vaccine.trim() || !form.given_on}
			oncancel={() => (adding = false)}
		/>
	</form>
</Dialog>
{#if removing}
	<ReasonDialog
		title="Hapus imunisasi"
		description="{removing.vaccine}, {formatDate(removing.given_on)}."
		label="Hapus"
		act={remove}
		onclose={() => (removing = null)}
	/>
{/if}
