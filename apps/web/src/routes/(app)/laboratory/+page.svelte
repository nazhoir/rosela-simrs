<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The laboratory: today's orders, specimen collection, results with flags
     against the reference, validation and the printed report; and the list
     of tests the laboratory offers. -->
<script lang="ts">
	import { Empty } from '@rosela/ui';
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
	import { api } from '#lib/api.js';
	import { poll } from '#lib/browser.js';
	import FormError from '#lib/components/form-error.svelte';
	import OrderList from '#lib/components/order-list.svelte';
	import StatusFilter from '#lib/components/status-filter.svelte';
	import ViewSwitch from '#lib/components/view-switch.svelte';
	import { formatTime } from '#lib/format.js';
	import { countByStatus, worklist } from '#lib/orders.js';
	import { session } from '#lib/session.svelte.js';
	import OrderDetails from './order-details.svelte';
	import Antibiogram from './antibiogram.svelte';
	import ResultsDialog from './results-dialog.svelte';
	import Studies from './studies.svelte';
	import StudyExams from './study-exams.svelte';
	import Panels from './panels.svelte';
	import Tests from './tests.svelte';

	const facility_id = session.facilityId!;
	const canManage = session.can('lab.test.manage');
	type Status = Schemas['LabOrderStatus'];
	const filters: [Status | 'all', string][] = [
		['all', 'Semua'],
		['ordered', t('lab.status.ordered')],
		['collected', t('lab.status.collected')],
		['resulted', t('lab.status.resulted')],
		['validated', t('lab.status.validated')]
	];
	const views = [
		['orders', 'Permintaan'],
		['pathology', 'Patologi anatomi'],
		['microbiology', 'Mikrobiologi'],
		['antibiogram', 'Antibiogram'],
		['tests', 'Daftar pemeriksaan'],
		['panels', 'Paket'],
		['study-exams', 'Daftar PA dan mikrobiologi']
	] as const;
	let view = $state<(typeof views)[number][0]>('orders');
	let filter = $state<Status | 'all'>('all');
	let orders = $state<Schemas['LabOrderEntry'][]>([]);
	let current = $state<Schemas['LabOrder'] | null>(null);
	let conclusion = $state('');
	let suggestion = $state('');
	let cancelReason = $state('');
	let failure = $state<string | null>(null);
	let busy = $state(false);
	let resultsDialog = $state<ReturnType<typeof ResultsDialog>>();

	const counts = $derived(countByStatus(filters, orders));
	const shown = $derived(worklist(orders, filter));

	async function loadOrders() {
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/lab/orders', {
			params: { path: { facility_id } }
		});
		if (data) orders = data.items;
		else failure = errorText(error);
	}
	$effect(() => {
		return poll(loadOrders);
	});

	function take(o: Schemas['LabOrder']) {
		current = o;
		conclusion = o.conclusion ?? '';
		suggestion = o.suggestion ?? '';
		cancelReason = '';
	}

	async function open(id: string) {
		const { data, error } = await api.GET(
			'/api/v1/facilities/{facility_id}/lab/orders/{order_id}',
			{
				params: { path: { facility_id, order_id: id } }
			}
		);
		if (data) take(data);
		else failure = errorText(error);
	}

	async function after(res: { data?: Schemas['LabOrder']; error?: unknown }) {
		busy = false;
		if (res.data) {
			failure = null;
			take(res.data);
			await loadOrders();
		} else failure = errorText(res.error);
	}

	async function collect() {
		busy = true;
		await after(
			await api.POST('/api/v1/facilities/{facility_id}/lab/orders/{order_id}/collect', {
				params: { path: { facility_id, order_id: current!.entry.id } }
			})
		);
	}

	async function validate() {
		busy = true;
		await after(
			await api.POST('/api/v1/facilities/{facility_id}/lab/orders/{order_id}/validate', {
				params: { path: { facility_id, order_id: current!.entry.id } },
				body: { conclusion: conclusion || undefined, suggestion: suggestion || undefined }
			})
		);
	}

	async function cancel() {
		busy = true;
		await after(
			await api.POST('/api/v1/facilities/{facility_id}/lab/orders/{order_id}/cancel', {
				params: { path: { facility_id, order_id: current!.entry.id } },
				body: { reason: cancelReason }
			})
		);
	}
</script>

<div class="flex flex-wrap items-end justify-between gap-4 print:hidden">
	<div>
		<h1 class="text-2xl font-extrabold">{t('nav.laboratory')}</h1>
		<p class="text-sm text-muted-foreground">
			Permintaan dari poli hari ini. Cito tampil paling atas.
		</p>
	</div>
	<ViewSwitch views={canManage ? views : views.slice(0, 4)} bind:value={view} />
</div>

<FormError message={failure} />

{#if view === 'orders'}
	<StatusFilter {filters} {counts} bind:value={filter} class="print:hidden" />
	<div class="flex flex-wrap items-start gap-4">
		<OrderList
			orders={shown}
			selected={current?.entry.id}
			onopen={open}
			status={(o) => t(`lab.status.${o.status}`)}
		>
			{#snippet detail(o)}
				{o.number} · {o.unit_name} · {formatTime(o.ordered_at)} · {o.item_count} pemeriksaan
			{/snippet}
		</OrderList>

		<section class="grid min-w-0 flex-[3_1_520px] gap-4">
			{#if current}
				<OrderDetails
					{current}
					{busy}
					bind:conclusion
					bind:suggestion
					bind:cancelReason
					oncollect={collect}
					onresults={() => {
						failure = null;
						resultsDialog?.start(current!);
					}}
					onvalidate={validate}
					oncancel={cancel}
				/>
			{:else}
				<Empty.Root class="border bg-card">
					<Empty.Description>
						Pilih permintaan di daftar untuk mengambil sampel, mengisi hasil atau memvalidasi.
					</Empty.Description>
				</Empty.Root>
			{/if}
		</section>
	</div>
{:else if view === 'pathology' || view === 'microbiology'}
	{#key view}<Studies kind={view} />{/key}
{:else if view === 'antibiogram'}
	<Antibiogram />
{:else if view === 'tests'}
	<Tests />
{:else if view === 'panels'}
	<Panels />
{:else}
	<StudyExams />
{/if}

<ResultsDialog
	bind:this={resultsDialog}
	onsaved={(order) => {
		take(order);
		void loadOrders();
	}}
/>
