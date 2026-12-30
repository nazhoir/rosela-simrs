<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The patient, team and times of an operation. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { formatDateTime, t } from '@rosela/i18n';
	import { Badge, Card } from '@rosela/ui';
	import { formatDate, sexShort } from '#lib/format.js';

	let { booking }: { booking: Schemas['SurgeryBooking'] } = $props();

	const statusTone = (s: Schemas['BookingStatus']) =>
		s === 'completed' ? 'success' : s === 'in_progress' ? 'primary' : 'neutral';
</script>

<Card>
	<div class="flex flex-wrap items-start justify-between gap-3">
		<div>
			<p class="text-lg font-bold">{booking.patient_name}</p>
			<p class="text-sm text-muted-foreground">
				No. RM {booking.mrn} · {sexShort(booking.sex)} · {formatDate(booking.birth_date)}
				({booking.age_years} tahun) · {booking.unit_name}
			</p>
			<p class="mt-1 text-sm"><strong>{booking.planned_procedure}</strong></p>
			<p class="text-sm">Diagnosis: {booking.diagnosis}</p>
			<p class="font-mono text-xs text-muted-foreground">{booking.number}</p>
		</div>
		<span class="flex gap-1">
			{#if booking.urgency !== 'elective'}
				<Badge tone="danger">{t(`surgery.urgency.${booking.urgency}`)}</Badge>
			{/if}
			<Badge tone={statusTone(booking.status)}>
				{t(`surgery.status.${booking.status}`)}
			</Badge>
		</span>
	</div>
	<dl class="mt-3 grid gap-x-6 gap-y-1 text-sm sm:grid-cols-2">
		<div>
			<dt class="text-muted-foreground">Jadwal</dt>
			<dd>
				{booking.theatre_name}, {formatDateTime(booking.scheduled_at)} ({booking.expected_minutes}
				menit)
			</dd>
		</div>
		<div>
			<dt class="text-muted-foreground">Operator</dt>
			<dd>{booking.surgeon_name}</dd>
		</div>
		<div>
			<dt class="text-muted-foreground">Anestesi</dt>
			<dd>
				{t(`surgery.anaesthesia.${booking.anaesthesia}`)}
				{booking.anaesthetist_name ? `· ${booking.anaesthetist_name}` : ''}
			</dd>
		</div>
		<div>
			<dt class="text-muted-foreground">Status ASA</dt>
			<dd>
				{booking.asa_class ? `ASA ${booking.asa_class}${booking.asa_emergency ? 'E' : ''}` : '-'}
			</dd>
		</div>
		{#if booking.started_at}
			<div>
				<dt class="text-muted-foreground">Mulai</dt>
				<dd>{formatDateTime(booking.started_at)}</dd>
			</div>
		{/if}
		{#if booking.ended_at}
			<div>
				<dt class="text-muted-foreground">Selesai</dt>
				<dd>{formatDateTime(booking.ended_at)}</dd>
			</div>
		{/if}
		{#if booking.tariff_name}
			<div>
				<dt class="text-muted-foreground">Tarif</dt>
				<dd>{booking.tariff_name}</dd>
			</div>
		{/if}
		{#if booking.cancelled_reason}
			<div>
				<dt class="text-muted-foreground">Alasan batal</dt>
				<dd>{booking.cancelled_reason}</dd>
			</div>
		{/if}
	</dl>
	{#if booking.note}<p class="mt-2 text-sm">Catatan: {booking.note}</p>{/if}
</Card>
