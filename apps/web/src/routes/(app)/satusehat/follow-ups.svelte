<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- What followed today's visits to SATUSEHAT: reports and other parts of the
     record, those with a problem first. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
	import { Badge, Button, Card, DataTable, Table } from '@rosela/ui';
	import { onMount } from 'svelte';
	import { api } from '#lib/api.js';
	import { poll } from '#lib/browser.js';
	import FormError from '#lib/components/form-error.svelte';
	import { formatTime } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';

	const facility_id = session.facilityId!;
	const canManage = session.can('integration.satusehat.manage');
	let items = $state<Schemas['SatusehatFollowUp'][]>([]);
	let failure = $state<string | null>(null);
	let busy = $state<string | null>(null);

	async function load() {
		const { data } = await api.GET('/api/v1/facilities/{facility_id}/satusehat/follow-ups', {
			params: { path: { facility_id } }
		});
		items = data?.items ?? [];
	}
	onMount(() => poll(load));

	async function resend(x: Schemas['SatusehatFollowUp']) {
		busy = x.kind + x.order_id;
		const { error } = await api.POST(
			'/api/v1/facilities/{facility_id}/satusehat/follow-ups/{kind}/{order_id}/resend',
			{ params: { path: { facility_id, kind: x.kind, order_id: x.order_id } } }
		);
		busy = null;
		failure = error ? errorText(error) : null;
		await load();
	}

	const tones = {
		sent: 'success',
		failed: 'danger',
		queued: 'neutral',
		skipped: 'neutral'
	} as const;
	const count = (status: Schemas['SubmissionStatus']) =>
		items.filter((i) => i.status === status).length;
</script>

<Card title="Data yang menyusul hari ini" contentClass="grid gap-3">
	<p class="text-sm text-muted-foreground">
		{count('sent')} terkirim · {count('queued')} menunggu · {count('failed')} gagal
	</p>
	<FormError message={failure} />
	<DataTable
		columns={['Pasien', 'Data', 'Status', 'Keterangan', '']}
		rows={items}
		empty="Belum ada data yang menyusul hari ini."
	>
		{#snippet row(i)}
			<Table.Cell class="px-3 py-2">
				<span class="font-medium">{i.patient_name}</span>
				<span class="block text-xs text-muted-foreground">{i.mrn} · {i.queue_code}</span>
			</Table.Cell>
			<Table.Cell class="px-3 py-2">{t(`follow_up.kind.${i.kind}`)}</Table.Cell>
			<Table.Cell class="px-3 py-2">
				<Badge tone={tones[i.status]}>{t(`submission.status.${i.status}`)}</Badge>
				{#if i.sent_at}
					<span class="block text-xs text-muted-foreground">{formatTime(i.sent_at)}</span>
				{/if}
			</Table.Cell>
			<Table.Cell class="max-w-md px-3 py-2">
				{#if i.problem}<p>{t(`submission.problem.${i.problem}`)}</p>{/if}
				{#if i.detail}<p class="text-xs break-words text-muted-foreground">{i.detail}</p>{/if}
				{#if i.status === 'queued' && !i.visit_sent}
					<p class="text-xs text-muted-foreground">Menunggu kunjungannya terkirim.</p>
				{/if}
			</Table.Cell>
			<Table.Cell class="px-3 py-2 text-right">
				{#if canManage && i.visit_sent && (i.status === 'failed' || i.status === 'skipped')}
					<Button
						size="sm"
						variant="outline"
						loading={busy === i.kind + i.order_id}
						onclick={() => resend(i)}
					>
						Kirim ulang
					</Button>
				{/if}
			</Table.Cell>
		{/snippet}
	</DataTable>
</Card>
