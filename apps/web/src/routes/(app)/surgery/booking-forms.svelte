<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The forms of one operation: the next checklist phase, the operation
     report, another time or theatre, and cancelling it. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
	import {
		Dialog,
		Field,
		FieldLegend,
		FieldSet,
		Input,
		Label,
		RadioGroup,
		Select,
		Textarea
	} from '@rosela/ui';
	import { untrack } from 'svelte';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import { readNumber } from '#lib/format.js';
	import { given } from '#lib/forms.js';
	import TemplatePicker from '#lib/components/template-picker.svelte';
	import { session } from '#lib/session.svelte.js';

	type Booking = Schemas['SurgeryBooking'];
	type AnswerValue = Schemas['Answer'];

	let {
		booking,
		phase,
		items,
		theatres,
		onsaved
	}: {
		booking: Booking;
		/** The next checklist phase and its items. */
		phase: Schemas['ChecklistPhase'] | null;
		items: Schemas['ChecklistItem'][];
		/** The theatres in use. */
		theatres: Schemas['Theatre'][];
		onsaved: (booking: Booking) => void;
	} = $props();

	const facility_id = session.facilityId!;
	const path = $derived({ facility_id, booking_id: booking.id });
	let dialog = $state<'checklist' | 'report' | 'move' | 'cancel' | null>(null);
	let failure = $state<string | null>(null);
	let busy = $state(false);

	function localInput(iso: string): string {
		const d = new Date(iso);
		const pad = (n: number) => String(n).padStart(2, '0');
		return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}T${pad(d.getHours())}:${pad(d.getMinutes())}`;
	}

	// The page mounts this component again when another booking is picked or
	// one is saved; a refresh of the list must not clear what was typed.
	const initial = untrack(() => booking);
	let answers = $state<Record<string, AnswerValue | ''>>({});
	let checklistNote = $state('');
	let cancelReason = $state('');
	let report = $state({
		preoperative_diagnosis: initial.diagnosis,
		postoperative_diagnosis: initial.diagnosis,
		procedure_performed: initial.planned_procedure,
		findings: '',
		complications: '',
		blood_loss_ml: '',
		specimen: '',
		implant: ''
	});
	let move = $state({
		theatre_id: initial.theatre_id,
		scheduled_at: localInput(initial.scheduled_at),
		expected_minutes: initial.expected_minutes
	});

	export function open(which: NonNullable<typeof dialog>) {
		failure = null;
		dialog = which;
	}

	function close() {
		dialog = null;
		failure = null;
	}

	function after(res: { data?: Booking; error?: unknown }) {
		busy = false;
		if (res.data) {
			close();
			onsaved(res.data);
		} else failure = errorText(res.error);
	}

	async function saveChecklist(e: SubmitEvent) {
		e.preventDefault();
		if (!phase) return;
		busy = true;
		const filled: Record<string, AnswerValue> = {};
		for (const [k, v] of Object.entries(answers)) if (v) filled[k] = v;
		await after(
			await api.POST('/api/v1/facilities/{facility_id}/surgery/bookings/{booking_id}/checklist', {
				params: { path },
				body: { phase, answers: filled, note: checklistNote.trim() || undefined }
			})
		);
	}

	async function saveReport(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		await after(
			await api.POST('/api/v1/facilities/{facility_id}/surgery/bookings/{booking_id}/report', {
				params: { path },
				body: {
					preoperative_diagnosis: report.preoperative_diagnosis,
					postoperative_diagnosis: report.postoperative_diagnosis,
					procedure_performed: report.procedure_performed,
					findings: given(report.findings),
					complications: given(report.complications),
					blood_loss_ml: readNumber(report.blood_loss_ml),
					specimen: given(report.specimen),
					implant: given(report.implant)
				}
			})
		);
	}

	async function cancel(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		await after(
			await api.POST('/api/v1/facilities/{facility_id}/surgery/bookings/{booking_id}/cancel', {
				params: { path },
				body: { reason: cancelReason }
			})
		);
	}

	async function reschedule(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		await after(
			await api.PUT('/api/v1/facilities/{facility_id}/surgery/bookings/{booking_id}/schedule', {
				params: { path },
				body: {
					theatre_id: move.theatre_id,
					scheduled_at: new Date(move.scheduled_at).toISOString(),
					expected_minutes: Number(move.expected_minutes)
				}
			})
		);
	}
</script>

<Dialog
	open={dialog === 'checklist' && !!phase}
	title={phase ? t(`surgery.phase.${phase}`) : ''}
	description="{booking.patient_name} · {booking.planned_procedure}"
	error={failure}
	onclose={close}
>
	<form class="grid gap-3" onsubmit={saveChecklist} novalidate>
		{#each items as i (i.code)}
			<FieldSet class="flex flex-wrap items-center gap-3 text-sm">
				<FieldLegend class="sr-only">{t(`surgery.item.${i.code}`)}</FieldLegend>
				<span class="min-w-64 flex-1">{t(`surgery.item.${i.code}`)}</span>
				<RadioGroup.Root
					class="flex flex-wrap items-center gap-4"
					name={i.code}
					bind:value={() => answers[i.code] ?? '', (v) => (answers[i.code] = v as AnswerValue | '')}
				>
					<Label class="font-normal"><RadioGroup.Item value="yes" /> Ya</Label>
					{#if i.may_not_apply}
						<Label class="font-normal">
							<RadioGroup.Item value="not_applicable" /> Tidak berlaku
						</Label>
					{/if}
				</RadioGroup.Root>
			</FieldSet>
		{/each}
		<Field label="Catatan" id="ck-note">
			<Input id="ck-note" bind:value={checklistNote} />
		</Field>
		<FormActions label="Simpan checklist" loading={busy} oncancel={close} />
	</form>
</Dialog>

<Dialog
	open={dialog === 'report'}
	title="Laporan operasi"
	description={booking.patient_name}
	size="lg"
	error={failure}
	onclose={close}
>
	<form class="grid gap-4" onsubmit={saveReport} novalidate>
		<div class="grid gap-4 sm:grid-cols-2">
			<Field label="Diagnosis pra operasi" id="r-pre">
				<Input id="r-pre" bind:value={report.preoperative_diagnosis} />
			</Field>
			<Field label="Diagnosis pasca operasi" id="r-post">
				<Input id="r-post" bind:value={report.postoperative_diagnosis} />
			</Field>
			<div class="sm:col-span-2">
				<Field label="Tindakan yang dikerjakan" id="r-proc">
					<TemplatePicker
						list="operation_report"
						text={report.procedure_performed}
						onpick={(v) => (report.procedure_performed = v)}
					/>
					<Textarea id="r-proc" bind:value={report.procedure_performed} rows={3} />
				</Field>
			</div>
			<div class="sm:col-span-2">
				<Field label="Temuan" id="r-find">
					<Textarea id="r-find" bind:value={report.findings} rows={3} />
				</Field>
			</div>
			<Field label="Komplikasi" id="r-comp">
				<Input id="r-comp" bind:value={report.complications} />
			</Field>
			<Field label="Perdarahan (ml)" id="r-blood">
				<Input id="r-blood" type="number" min="0" bind:value={report.blood_loss_ml} />
			</Field>
			<Field label="Spesimen" id="r-spec">
				<Input id="r-spec" bind:value={report.specimen} />
			</Field>
			<Field label="Implan" id="r-impl">
				<Input id="r-impl" bind:value={report.implant} />
			</Field>
		</div>
		<FormActions label="Simpan laporan" loading={busy} oncancel={close} />
	</form>
</Dialog>

<Dialog
	open={dialog === 'move'}
	title="Ubah jadwal operasi"
	size="sm"
	error={failure}
	onclose={close}
>
	<form class="grid gap-4" onsubmit={reschedule} novalidate>
		<Field label="Kamar" id="m-theatre">
			<Select id="m-theatre" bind:value={move.theatre_id}>
				{#each theatres as x (x.id)}<option value={x.id}>{x.name}</option>{/each}
			</Select>
		</Field>
		<Field label="Waktu" id="m-at">
			<Input id="m-at" type="datetime-local" bind:value={move.scheduled_at} />
		</Field>
		<Field label="Perkiraan durasi (menit)" id="m-min">
			<Input id="m-min" type="number" min="10" bind:value={move.expected_minutes} />
		</Field>
		<FormActions label="Simpan jadwal" loading={busy} oncancel={close} />
	</form>
</Dialog>

<Dialog
	open={dialog === 'cancel'}
	title="Batalkan operasi"
	size="sm"
	error={failure}
	onclose={close}
>
	<form class="grid gap-4" onsubmit={cancel}>
		<Field label="Alasan batal" id="cancel-reason">
			<Input id="cancel-reason" bind:value={cancelReason} />
		</Field>
		<FormActions
			label="Batalkan operasi"
			loading={busy}
			disabled={!cancelReason.trim()}
			oncancel={close}
		/>
	</form>
</Dialog>
