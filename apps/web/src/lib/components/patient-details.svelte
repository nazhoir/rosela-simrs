<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- What may be recorded about a patient beyond the identity: a note for the
     staff, ethnic group, language, disabilities, employer, and membership of
     the armed forces or the police. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
	import {
		Alert,
		Button,
		Card,
		Checkbox,
		Dialog,
		Field,
		FieldLegend,
		FieldSet,
		Input,
		Label,
		Select,
		Textarea
	} from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import { session } from '#lib/session.svelte.js';

	let { patientId }: { patientId: string } = $props();

	const facility_id = session.facilityId!;
	const disabilities = [
		'physical',
		'vision',
		'hearing',
		'speech',
		'intellectual',
		'mental'
	] as const;
	const forces = ['army', 'navy', 'air_force', 'police'];
	const statuses = ['active', 'retired', 'civil_servant', 'family'];
	const typed = [
		['ethnicity', 'Suku'],
		['language', 'Bahasa sehari-hari'],
		['employer', 'Instansi atau perusahaan']
	] as const;
	const ofForce = [
		['force_grade', 'Golongan'],
		['force_rank', 'Pangkat'],
		['force_unit', 'Satuan'],
		['force_position', 'Jabatan']
	] as const;
	type Key = (typeof typed)[number][0] | (typeof ofForce)[number][0];

	let details = $state<Schemas['PatientDetails'] | null>(null);
	let values = $state<Schemas['PatientDetailValues'] | null>(null);
	let open = $state(false);
	let failure = $state<string | null>(null);
	let busy = $state(false);
	const empty = {
		ethnicity: '',
		language: '',
		employer: '',
		force: '',
		force_status: '',
		force_grade: '',
		force_rank: '',
		force_unit: '',
		force_position: '',
		note: '',
		disabilities: [] as string[]
	};
	let form = $state({ ...empty });

	$effect(() => {
		const patient_id = patientId;
		api
			.GET('/api/v1/facilities/{facility_id}/patients/{patient_id}/details', {
				params: { path: { facility_id, patient_id } }
			})
			.then(({ data }) => (details = data ?? null));
	});

	async function start() {
		const d = details;
		form = { ...empty, disabilities: [...(d?.disabilities ?? [])] };
		for (const key of Object.keys(empty) as (keyof typeof empty)[])
			if (key !== 'disabilities') form[key] = d?.[key] ?? '';
		failure = null;
		open = true;
		const known = await api.GET('/api/v1/facilities/{facility_id}/patient-detail-values', {
			params: { path: { facility_id } }
		});
		values = known.data ?? null;
	}

	async function save(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		failure = null;
		const text = (key: Key | 'note') => form[key].trim() || null;
		const { data, error } = await api.PUT(
			'/api/v1/facilities/{facility_id}/patients/{patient_id}/details',
			{
				params: { path: { facility_id, patient_id: patientId } },
				body: {
					ethnicity: text('ethnicity'),
					language: text('language'),
					employer: text('employer'),
					disabilities: form.disabilities as Schemas['Disability'][],
					force: (form.force || null) as Schemas['Force'] | null,
					force_status: (form.force ? form.force_status || null : null) as
						Schemas['ForceStatus'] | null,
					force_grade: text('force_grade'),
					force_rank: text('force_rank'),
					force_unit: text('force_unit'),
					force_position: text('force_position'),
					note: text('note')
				}
			}
		);
		busy = false;
		if (data) {
			details = data;
			open = false;
		} else failure = errorText(error);
	}

	const facts = $derived(
		details
			? [
					['Suku', details.ethnicity],
					['Bahasa sehari-hari', details.language],
					['Disabilitas', (details.disabilities ?? []).map((d) => t(`disability.${d}`)).join(', ')],
					['Instansi atau perusahaan', details.employer],
					[
						'TNI atau POLRI',
						details.force
							? `${t(`force.${details.force}`)}, ${t(`force.status.${details.force_status}`)}`
							: null
					],
					...ofForce
						.filter(([key]) => details?.[key])
						.map(([key, label]) => [label, details?.[key]] as [string, string])
				]
			: []
	);
</script>

{#snippet suggested(key: Key, label: string)}
	<Field {label} id="detail-{key}">
		<Input
			id="detail-{key}"
			list="detail-{key}-values"
			autocomplete="off"
			maxlength={key === 'employer' ? 200 : 100}
			bind:value={form[key]}
		/>
		<datalist id="detail-{key}-values">
			{#each values?.[key] ?? [] as v (v)}<option value={v}></option>{/each}
		</datalist>
	</Field>
{/snippet}

{#if details}
	<Card title="Data tambahan">
		<div class="grid gap-4">
			{#if details.note}<Alert>{details.note}</Alert>{/if}
			<dl class="grid gap-x-6 gap-y-3 text-sm sm:grid-cols-2 lg:grid-cols-3">
				{#each facts as [label, value] (label)}
					<div class="grid gap-0.5">
						<dt class="text-muted-foreground">{label}</dt>
						<dd>{value || '-'}</dd>
					</div>
				{/each}
			</dl>
			{#if session.can('patient.patient.manage')}
				<div>
					<Button variant="outline" onclick={start}>Ubah data tambahan</Button>
				</div>
			{/if}
		</div>
	</Card>
{/if}

<Dialog
	bind:open
	title="Data tambahan pasien"
	description="Semua isian boleh kosong. Isi yang dipakai di fasilitas ini."
	size="xl"
	error={failure}
>
	<form class="grid gap-5" onsubmit={save} novalidate>
		<Field
			label="Catatan untuk petugas"
			id="detail-note"
			hint="Tampil saat pasien didaftarkan. Catatan klinis tetap ditulis di rekam medis."
		>
			<Textarea id="detail-note" rows={2} maxlength={1000} bind:value={form.note} />
		</Field>
		<div class="grid gap-x-4 gap-y-3.5 sm:grid-cols-3">
			{#each typed as [key, label] (key)}{@render suggested(key, label)}{/each}
		</div>
		<FieldSet class="grid gap-1.5">
			<FieldLegend class="pb-1.5 text-sm font-medium">Disabilitas</FieldLegend>
			<div class="flex flex-wrap gap-x-5 gap-y-2">
				{#each disabilities as d (d)}
					<Label class="font-normal">
						<Checkbox
							checked={form.disabilities.includes(d)}
							onCheckedChange={(on: boolean) =>
								(form.disabilities = on
									? [...form.disabilities, d]
									: form.disabilities.filter((x) => x !== d))}
						/>
						{t(`disability.${d}`)}
					</Label>
				{/each}
			</div>
		</FieldSet>
		<div class="grid gap-x-4 gap-y-3.5 sm:grid-cols-2">
			<Field label="TNI atau POLRI" id="detail-force">
				<Select id="detail-force" bind:value={form.force}>
					<option value="">Bukan</option>
					{#each forces as f (f)}<option value={f}>{t(`force.${f}`)}</option>{/each}
				</Select>
			</Field>
			{#if form.force}
				<Field label="Status" id="detail-force_status">
					<Select id="detail-force_status" bind:value={form.force_status}>
						<option value="">Pilih status</option>
						{#each statuses as s (s)}<option value={s}>{t(`force.status.${s}`)}</option>{/each}
					</Select>
				</Field>
				{#each ofForce as [key, label] (key)}{@render suggested(key, label)}{/each}
			{/if}
		</div>
		<FormActions loading={busy} oncancel={() => (open = false)} />
	</form>
</Dialog>
