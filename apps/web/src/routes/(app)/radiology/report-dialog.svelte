<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The radiologist's report, or an addendum to a released one. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText } from '@rosela/i18n';
	import { Dialog, Field, Input, Textarea } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import TemplatePicker from '#lib/components/template-picker.svelte';
	import { session } from '#lib/session.svelte.js';

	type Order = Schemas['RadiologyOrder'];
	let { onsaved }: { onsaved: (order: Order) => void } = $props();

	const facility_id = session.facilityId!;
	let open = $state(false);
	let failure = $state<string | null>(null);
	let busy = $state(false);
	let current = $state<Order | null>(null);
	let report = $state({ findings: '', impression: '', addendum_reason: '' });

	export function start(order: Order) {
		current = order;
		report = {
			findings: order.report?.findings ?? '',
			impression: order.report?.impression ?? '',
			addendum_reason: ''
		};
		failure = null;
		open = true;
	}

	function close() {
		open = false;
		failure = null;
	}

	async function saveReport(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const { data, error } = await api.POST(
			'/api/v1/facilities/{facility_id}/radiology/orders/{order_id}/report',
			{
				params: { path: { facility_id, order_id: current!.id } },
				body: {
					findings: report.findings,
					impression: report.impression,
					addendum_reason: report.addendum_reason || undefined
				}
			}
		);
		busy = false;
		if (data) {
			close();
			onsaved(data);
		} else failure = errorText(error);
	}
</script>

<Dialog
	{open}
	title={current?.status === 'reported' ? 'Adendum ekspertise' : 'Tulis ekspertise'}
	description={current ? `${current.patient_name} · ${current.exam_name}` : undefined}
	error={failure}
	onclose={close}
>
	<form class="grid gap-4" onsubmit={saveReport} novalidate>
		<Field label="Temuan" id="findings">
			<TemplatePicker
				list="radiology_report"
				text={report.findings}
				onpick={(v) => (report.findings = v)}
			/>
			<Textarea id="findings" bind:value={report.findings} rows={6} />
		</Field>
		<Field label="Kesan" id="impression">
			<Textarea id="impression" bind:value={report.impression} rows={2} />
		</Field>
		{#if current?.status === 'reported'}
			<Field label="Alasan adendum" id="addendum">
				<Input id="addendum" bind:value={report.addendum_reason} />
			</Field>
		{/if}
		<FormActions
			label={current?.status === 'reported' ? 'Simpan adendum' : 'Rilis ekspertise'}
			loading={busy}
			oncancel={close}
		/>
	</form>
</Dialog>
