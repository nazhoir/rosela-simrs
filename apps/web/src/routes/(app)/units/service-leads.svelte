<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The doctor responsible for each supporting service; the name is on the
     reports released from then on. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
	import { Card, Field, Select } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormError from '#lib/components/form-error.svelte';
	import { session } from '#lib/session.svelte.js';

	const path = { facility_id: session.facilityId! };
	const canManage = session.can('core.unit.manage') && session.can('core.employee.read');
	const services: Schemas['SupportService'][] = [
		'laboratory',
		'pathology',
		'microbiology',
		'radiology',
		'dialysis',
		'blood_bank'
	];
	let leads = $state<Schemas['ServiceLead'][]>([]);
	let doctors = $state<Schemas['Employee'][]>([]);
	let failure = $state<string | null>(null);

	const leadOf = (service: string) => leads.find((l) => l.service === service);

	$effect(() => {
		api
			.GET('/api/v1/facilities/{facility_id}/service-leads', { params: { path } })
			.then(({ data }) => (leads = data?.items ?? []));
		if (canManage)
			api
				.GET('/api/v1/facilities/{facility_id}/employees', { params: { path } })
				.then(({ data }) => {
					doctors = (data?.items ?? []).filter(
						(e) =>
							e.is_active && ['doctor', 'specialist', 'dentist'].includes(e.practitioner_kind ?? '')
					);
				});
	});

	async function set(service: Schemas['SupportService'], employee_id: string) {
		const { data, error } = await api.PUT(
			'/api/v1/facilities/{facility_id}/service-leads/{service}',
			{ params: { path: { ...path, service } }, body: { employee_id: employee_id || undefined } }
		);
		if (data) leads = data.items;
		failure = data ? null : errorText(error);
	}
</script>

<Card
	title="Dokter penanggung jawab"
	description="Namanya tercantum di hasil yang dirilis setelah ini."
>
	<FormError message={failure} />
	<div class="grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
		{#each services as s (s)}
			{#if canManage}
				<Field label={t(`service.${s}`)} id="lead-{s}">
					<Select
						id="lead-{s}"
						value={leadOf(s)?.employee_id ?? ''}
						onchange={(e) => set(s, e.currentTarget.value)}
					>
						<option value="">Belum ditentukan</option>
						{#each doctors as d (d.id)}<option value={d.id}>{d.full_name}</option>{/each}
					</Select>
				</Field>
			{:else}
				<div class="text-sm">
					<p class="text-muted-foreground">{t(`service.${s}`)}</p>
					<p>{leadOf(s)?.employee_name ?? 'Belum ditentukan'}</p>
				</div>
			{/if}
		{/each}
	</div>
</Card>
