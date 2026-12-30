<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Notes that an examination was done, with the study in the PACS. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText } from '@rosela/i18n';
	import { Dialog, Field, Input } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import { session } from '#lib/session.svelte.js';

	type Order = Schemas['RadiologyOrder'];
	let { onsaved }: { onsaved: (order: Order) => void } = $props();

	const facility_id = session.facilityId!;
	let open = $state(false);
	let failure = $state<string | null>(null);
	let busy = $state(false);
	let current = $state<Order | null>(null);
	let perform = $state({ study_instance_uid: '', note: '' });

	export function start(order: Order) {
		current = order;
		perform = { study_instance_uid: order.study_instance_uid ?? '', note: '' };
		failure = null;
		open = true;
	}

	function close() {
		open = false;
		failure = null;
	}

	async function savePerform(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const { data, error } = await api.POST(
			'/api/v1/facilities/{facility_id}/radiology/orders/{order_id}/perform',
			{
				params: { path: { facility_id, order_id: current!.id } },
				body: {
					study_instance_uid: perform.study_instance_uid || undefined,
					note: perform.note || undefined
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
	title="Pemeriksaan dikerjakan"
	description={current ? `${current.patient_name} · ${current.exam_name}` : undefined}
	size="sm"
	error={failure}
	onclose={close}
>
	<form class="grid gap-4" onsubmit={savePerform} novalidate>
		<Field label="Study Instance UID (opsional)" id="uid">
			<Input id="uid" bind:value={perform.study_instance_uid} placeholder="1.2.840..." />
		</Field>
		<Field label="Catatan" id="perform-note">
			<Input id="perform-note" bind:value={perform.note} placeholder="Kontras, posisi, kendala" />
		</Field>
		<FormActions label="Tandai sudah dikerjakan" loading={busy} oncancel={close} />
	</form>
</Dialog>
