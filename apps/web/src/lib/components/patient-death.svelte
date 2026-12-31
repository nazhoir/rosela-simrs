<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The death of a patient: that it happened, and its causes for whoever
     reads medical records. Shows nothing for the living but a button. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatDateTime, t } from '@rosela/i18n';
	import { Alert, Button, Dialog, Field, Input, Select, Textarea } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import { localInput } from '#lib/clinical-forms.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import ReasonDialog from '#lib/components/reason-dialog.svelte';
	import { given } from '#lib/forms.js';
	import { session } from '#lib/session.svelte.js';

	let { patientId }: { patientId: string } = $props();
	const facility_id = session.facilityId!;
	const canManage = session.can('patient.death.manage');
	const places = ['here', 'before_arrival', 'home', 'other_facility', 'other'] as const;
	let death = $state<Schemas['Death'] | null>(null);
	let editing = $state(false);
	let removing = $state(false);
	let failure = $state<string | null>(null);
	let busy = $state(false);
	const empty = {
		died_at: '',
		place: 'here' as Schemas['DeathPlace'],
		immediate_cause: '',
		antecedent_cause: '',
		underlying_cause: '',
		underlying_code: '',
		other_conditions: '',
		note: ''
	};
	let form = $state({ ...empty });

	const causes = $derived(
		death
			? [
					['Penyebab langsung', death.immediate_cause],
					['Penyebab antara', death.antecedent_cause],
					[
						'Penyebab dasar',
						[death.underlying_code, death.underlying_cause].filter(Boolean).join(' ')
					],
					['Kondisi lain', death.other_conditions],
					['Catatan', death.note]
				].filter(([, text]) => text)
			: []
	);

	$effect(() => {
		const patient_id = patientId;
		api
			.GET('/api/v1/facilities/{facility_id}/patients/{patient_id}/death', {
				params: { path: { facility_id, patient_id } }
			})
			.then(({ data }) => (death = data?.death ?? null));
	});

	function start() {
		form = {
			died_at: localInput(death ? new Date(death.died_at) : new Date()),
			place: death?.place ?? 'home',
			immediate_cause: death?.immediate_cause ?? '',
			antecedent_cause: death?.antecedent_cause ?? '',
			underlying_cause: death?.underlying_cause ?? '',
			underlying_code: death?.underlying_code ?? '',
			other_conditions: death?.other_conditions ?? '',
			note: death?.note ?? ''
		};
		failure = null;
		editing = true;
	}

	async function save(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const { data, error } = await api.PUT(
			'/api/v1/facilities/{facility_id}/patients/{patient_id}/death',
			{
				params: { path: { facility_id, patient_id: patientId } },
				body: {
					died_at: new Date(form.died_at).toISOString(),
					place: form.place,
					immediate_cause: given(form.immediate_cause),
					antecedent_cause: given(form.antecedent_cause),
					underlying_cause: given(form.underlying_cause),
					underlying_code: given(form.underlying_code),
					other_conditions: given(form.other_conditions),
					note: given(form.note)
				}
			}
		);
		busy = false;
		if (data) {
			death = data;
			editing = false;
		} else failure = errorText(error);
	}

	async function remove(reason: string) {
		const { error } = await api.POST(
			'/api/v1/facilities/{facility_id}/patients/{patient_id}/death/remove',
			{ params: { path: { facility_id, patient_id: patientId } }, body: { reason } }
		);
		if (error) return errorText(error);
		death = null;
		return null;
	}
</script>

{#if death}
	<Alert role="status">
		<div class="grid gap-2">
			<p>
				<strong>Pasien sudah meninggal</strong>
				pada {formatDateTime(death.died_at)}, {t(`death.place.${death.place}`).toLowerCase()}.
			</p>
			{#if causes.length}
				<dl class="grid gap-1 text-sm">
					{#each causes as [label, text] (label)}
						<div class="flex flex-wrap gap-x-2">
							<dt class="text-muted-foreground">{label}:</dt>
							<dd>{text}</dd>
						</div>
					{/each}
				</dl>
			{/if}
			{#if canManage}
				<div class="flex flex-wrap gap-2">
					<Button size="sm" variant="outline" onclick={start}>Lengkapi penyebab kematian</Button>
					<Button size="sm" variant="ghost" onclick={() => (removing = true)}>Hapus</Button>
				</div>
			{/if}
		</div>
	</Alert>
{:else if canManage}
	<div><Button size="sm" variant="ghost" onclick={start}>Catat kematian pasien</Button></div>
{/if}

<Dialog
	bind:open={editing}
	title={death ? 'Penyebab kematian' : 'Catat kematian pasien'}
	description="Urut dari penyebab langsung ke penyebab dasar yang memulai rangkaiannya."
	size="lg"
	error={failure}
>
	<form class="grid gap-4" onsubmit={save}>
		<div class="grid gap-3 sm:grid-cols-2">
			<Field label="Waktu meninggal" id="died_at">
				<Input id="died_at" type="datetime-local" bind:value={form.died_at} />
			</Field>
			<Field label="Tempat" id="death-place">
				<Select id="death-place" bind:value={form.place}>
					{#each places as p (p)}<option value={p}>{t(`death.place.${p}`)}</option>{/each}
				</Select>
			</Field>
		</div>
		<Field label="Penyebab langsung" id="immediate_cause">
			<Input id="immediate_cause" maxlength={300} bind:value={form.immediate_cause} />
		</Field>
		<Field label="Penyebab antara" id="antecedent_cause">
			<Input id="antecedent_cause" maxlength={300} bind:value={form.antecedent_cause} />
		</Field>
		<Field label="Penyebab dasar" id="underlying_cause">
			<Input id="underlying_cause" maxlength={300} bind:value={form.underlying_cause} />
		</Field>
		<Field label="Kode ICD-10 penyebab dasar" id="underlying_code">
			<Input id="underlying_code" maxlength={10} bind:value={form.underlying_code} />
		</Field>
		<Field label="Kondisi lain yang ikut berperan" id="other_conditions">
			<Textarea
				id="other_conditions"
				rows={2}
				maxlength={1000}
				bind:value={form.other_conditions}
			/>
		</Field>
		<Field label="Catatan" id="death-note">
			<Textarea id="death-note" rows={2} maxlength={1000} bind:value={form.note} />
		</Field>
		<FormActions loading={busy} disabled={!form.died_at} oncancel={() => (editing = false)} />
	</form>
</Dialog>
{#if removing}
	<ReasonDialog
		title="Hapus catatan kematian"
		description="Untuk catatan di pasien yang salah."
		label="Hapus catatan"
		act={remove}
		onclose={() => (removing = false)}
	/>
{/if}
