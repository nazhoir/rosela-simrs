<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Radiology: today's orders by modality (the worklist the modalities take
     by accession number), performing, the radiologist's report and
     addenda, the printed report; the examination list and the PACS viewer
     link. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
	import { Empty, Field, Select } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import { poll } from '#lib/browser.js';
	import FormError from '#lib/components/form-error.svelte';
	import OrderList from '#lib/components/order-list.svelte';
	import StatusFilter from '#lib/components/status-filter.svelte';
	import ViewSwitch from '#lib/components/view-switch.svelte';
	import { formatTime } from '#lib/format.js';
	import { countByStatus, worklist } from '#lib/orders.js';
	import { session } from '#lib/session.svelte.js';
	import Exams from './exams.svelte';
	import { modalities } from './modalities.js';
	import OrderDetails from './order-details.svelte';
	import PerformDialog from './perform-dialog.svelte';
	import ReportDialog from './report-dialog.svelte';

	const facility_id = session.facilityId!;
	const canManage = session.can('radiology.exam.manage');
	type Status = Schemas['RadiologyStatus'];
	const filters: [Status | 'all', string][] = [
		['all', 'Semua'],
		['ordered', t('radiology.status.ordered')],
		['performed', t('radiology.status.performed')],
		['reported', t('radiology.status.reported')]
	];
	const views = [
		['orders', 'Permintaan'],
		['exams', 'Pemeriksaan dan PACS']
	] as const;
	let view = $state<'orders' | 'exams'>('orders');
	let filter = $state<Status | 'all'>('all');
	let modality = $state<Schemas['Modality'] | ''>('');
	let orders = $state<Schemas['RadiologyOrder'][]>([]);
	let current = $state<Schemas['RadiologyOrder'] | null>(null);
	let cancelReason = $state('');
	let failure = $state<string | null>(null);
	let performDialog = $state<ReturnType<typeof PerformDialog>>();
	let reportDialog = $state<ReturnType<typeof ReportDialog>>();

	const counts = $derived(countByStatus(filters, orders));
	const shown = $derived(worklist(orders, filter));

	async function loadOrders() {
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/radiology/orders', {
			params: { path: { facility_id }, query: { modality: modality || undefined } }
		});
		if (data) orders = data.items;
		else failure = errorText(error);
	}
	$effect(() => {
		void modality;
		return poll(loadOrders);
	});

	function take(o: Schemas['RadiologyOrder']) {
		current = o;
		cancelReason = '';
	}

	async function saved(order: Schemas['RadiologyOrder']) {
		take(order);
		await loadOrders();
	}

	async function open(id: string) {
		const res = await api.GET('/api/v1/facilities/{facility_id}/radiology/orders/{order_id}', {
			params: { path: { facility_id, order_id: id } }
		});
		if (res.data) take(res.data);
		else failure = errorText(res.error);
	}

	async function cancel() {
		const { data, error } = await api.POST(
			'/api/v1/facilities/{facility_id}/radiology/orders/{order_id}/cancel',
			{
				params: { path: { facility_id, order_id: current!.id } },
				body: { reason: cancelReason }
			}
		);
		if (data) {
			failure = null;
			await saved(data);
		} else failure = errorText(error);
	}
</script>

<div class="flex flex-wrap items-end justify-between gap-4 print:hidden">
	<div>
		<h1 class="text-2xl font-extrabold">{t('nav.radiology')}</h1>
		<p class="text-sm text-muted-foreground">
			Nomor permintaan dipakai sebagai accession number di modalitas dan PACS.
		</p>
	</div>
	<ViewSwitch views={canManage ? views : views.slice(0, 1)} bind:value={view} />
</div>

<FormError message={failure} />

{#if view === 'orders'}
	<div class="flex flex-wrap items-end gap-3 print:hidden">
		<StatusFilter {filters} {counts} bind:value={filter} />
		<Field label="Modalitas" id="modality">
			<Select id="modality" bind:value={modality}>
				<option value="">Semua</option>
				{#each modalities as m (m)}<option value={m}>{t(`modality.${m}`)}</option>{/each}
			</Select>
		</Field>
	</div>
	<div class="flex flex-wrap items-start gap-4">
		<OrderList
			orders={shown}
			selected={current?.id}
			onopen={open}
			status={(o) => t(`radiology.status.${o.status}`)}
		>
			{#snippet detail(o)}
				{o.exam_name} · {o.modality} · {formatTime(o.ordered_at)}
			{/snippet}
		</OrderList>

		<section class="grid min-w-0 flex-[3_1_520px] gap-4">
			{#if current}
				<OrderDetails
					{current}
					bind:cancelReason
					onperform={() => {
						failure = null;
						performDialog?.start(current!);
					}}
					onreport={() => {
						failure = null;
						reportDialog?.start(current!);
					}}
					oncancel={cancel}
				/>
			{:else}
				<Empty.Root class="border bg-card">
					<Empty.Description>
						Pilih permintaan di daftar untuk mengerjakan atau menulis ekspertise.
					</Empty.Description>
				</Empty.Root>
			{/if}
		</section>
	</div>
{:else}
	<Exams />
{/if}

<PerformDialog bind:this={performDialog} onsaved={saved} />
<ReportDialog bind:this={reportDialog} onsaved={saved} />
