<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The open order: the patient, the examination and its reports. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { formatDateTime, t } from '@rosela/i18n';
	import { Badge, Button, Card, Collapsible } from '@rosela/ui';
	import { openExternal } from '#lib/browser.js';
	import OrderFooter from '#lib/components/order-footer.svelte';
	import { formatDate, sexShort } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';

	let {
		current,
		cancelReason = $bindable(),
		onperform,
		onreport,
		oncancel
	}: {
		current: Schemas['RadiologyOrder'];
		cancelReason: string;
		onperform: () => void;
		onreport: () => void;
		oncancel: () => void;
	} = $props();

	const can = {
		perform: session.can('radiology.exam.perform'),
		report: session.can('radiology.report.write')
	};

	const number = (v: string) => Number(v).toLocaleString('id-ID', { maximumFractionDigits: 4 });
	/** The settings and dose in one line. */
	function exposed(x: Schemas['Exposure']) {
		return [
			x.tube_voltage ? `${number(x.tube_voltage)} kV` : null,
			x.tube_charge ? `${number(x.tube_charge)} mAs` : null,
			x.exposures ? `${x.exposures} pajanan` : null,
			x.dose && x.dose_unit
				? `dosis ${number(x.dose)} ${t(`radiology.dose_unit.${x.dose_unit}`)}`
				: null
		]
			.filter(Boolean)
			.join(' · ');
	}
</script>

<Card>
	<div class="flex flex-wrap items-start justify-between gap-3">
		<div>
			<p class="text-lg font-bold">{current.patient_name}</p>
			<p class="text-sm text-muted-foreground">
				No. RM {current.mrn} · {sexShort(current.sex)} · {formatDate(current.birth_date)}
				({current.age_years} tahun) · {current.unit_name}
			</p>
			<p class="mt-1 text-sm">
				<strong>{current.exam_name}</strong>
				{current.body_part ? `· ${current.body_part}` : ''} · {t(`modality.${current.modality}`)}
			</p>
			<p class="font-mono text-xs text-muted-foreground">Accession {current.number}</p>
			<p class="text-sm text-muted-foreground">
				Diminta {current.ordered_by_name}, {formatDateTime(current.ordered_at)}
			</p>
			{#if current.clinical_note}<p class="mt-1 text-sm">
					Klinis: {current.clinical_note}
				</p>{/if}
		</div>
		<span class="flex gap-1">
			{#if current.priority === 'urgent'}<Badge tone="danger">Cito</Badge>{/if}
			<Badge tone={current.status === 'reported' ? 'success' : 'neutral'}>
				{t(`radiology.status.${current.status}`)}
			</Badge>
		</span>
	</div>
	{#if current.viewer_link}
		<Button
			variant="link"
			type="button"
			class="h-auto p-0 mt-3 inline-block text-sm font-semibold text-primary underline print:hidden"
			onclick={() => openExternal(current.viewer_link!)}
		>
			Buka gambar di PACS
		</Button>
	{/if}
	{#if current.performed_at}
		<p class="mt-2 text-sm text-muted-foreground">
			Dikerjakan {current.performed_by_name}, {formatDateTime(current.performed_at)}
			{current.performed_note ? `· ${current.performed_note}` : ''}
		</p>
		{#if current.exposure}
			<p class="text-sm text-muted-foreground">{exposed(current.exposure)}</p>
		{/if}
	{/if}
</Card>

{#if current.status === 'ordered' && can.perform}
	<Card title="Pemeriksaan dikerjakan" class="print:hidden">
		<Button onclick={onperform}>Tandai sudah dikerjakan</Button>
	</Card>
{/if}

{#if current.report}
	<Card title="Ekspertise">
		<p class="text-sm whitespace-pre-line">{current.report.findings}</p>
		<p class="mt-2 text-sm"><strong>Kesan:</strong> {current.report.impression}</p>
		<p class="mt-2 text-xs text-muted-foreground">
			{current.report.reporter_name}, {formatDateTime(current.report.reported_at)}
			{current.report.addendum_reason ? ` · Adendum: ${current.report.addendum_reason}` : ''}
		</p>
		{#each current.earlier_reports as r (r.reported_at)}
			<Collapsible.Root class="mt-2 text-xs text-muted-foreground print:hidden">
				<Collapsible.Trigger class="cursor-pointer text-left underline-offset-4 hover:underline">
					Ekspertise sebelumnya, {formatDateTime(r.reported_at)}
				</Collapsible.Trigger>
				<Collapsible.Content>
					<p class="whitespace-pre-line">{r.findings}</p>
					<p>Kesan: {r.impression}</p>
				</Collapsible.Content>
			</Collapsible.Root>
		{/each}
	</Card>
{/if}

{#if ['performed', 'reported'].includes(current.status) && can.report}
	<div class="print:hidden">
		<Button onclick={onreport}>
			{current.status === 'reported' ? 'Tambah adendum' : 'Tulis ekspertise'}
		</Button>
	</div>
{/if}

<OrderFooter
	printLabel={current.status === 'reported' ? 'Cetak ekspertise' : undefined}
	cancellable={['ordered', 'performed'].includes(current.status) && can.perform}
	bind:reason={cancelReason}
	{oncancel}
/>
