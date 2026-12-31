<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The work list of pathology or microbiology: every specimen still open,
     or the studies of a period, and the open one with its report. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatDateTime, t } from '@rosela/i18n';
	import { Badge, Button, Card, Empty, Field, Input } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import { poll } from '#lib/browser.js';
	import FormError from '#lib/components/form-error.svelte';
	import OrderFooter from '#lib/components/order-footer.svelte';
	import OrderList from '#lib/components/order-list.svelte';
	import StudyReport from '#lib/components/study-report.svelte';
	import { formatDay, sexShort } from '#lib/format.js';
	import { given } from '#lib/forms.js';
	import { session } from '#lib/session.svelte.js';
	import StudyReportDialog from './study-report-dialog.svelte';

	let { kind }: { kind: Schemas['StudyKind'] } = $props();

	const facility_id = session.facilityId!;
	const can = {
		write: session.can('lab.result.write'),
		release: session.can('lab.result.validate')
	};
	let from = $state('');
	let to = $state('');
	let studies = $state<Schemas['Study'][]>([]);
	let current = $state<Schemas['Study'] | null>(null);
	let receivedNote = $state('');
	let cancelReason = $state('');
	let failure = $state<string | null>(null);
	let busy = $state(false);
	let dialog = $state<ReturnType<typeof StudyReportDialog>>();

	const shown = $derived(
		studies.toSorted((a, b) => (a.priority === b.priority ? 0 : a.priority === 'urgent' ? -1 : 1))
	);

	async function load() {
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/lab/studies', {
			params: {
				path: { facility_id },
				query: { kind, from: from || undefined, to: to || undefined }
			}
		});
		if (data) studies = data.items;
		else failure = errorText(error);
	}
	$effect(() => {
		void from;
		void to;
		return poll(load);
	});

	function take(s: Schemas['Study']) {
		current = s;
		receivedNote = '';
		cancelReason = '';
	}

	async function open(id: string) {
		const { data, error } = await api.GET(
			'/api/v1/facilities/{facility_id}/lab/studies/{study_id}',
			{ params: { path: { facility_id, study_id: id } } }
		);
		if (data) take(data);
		else failure = errorText(error);
	}

	async function after(res: { data?: Schemas['Study']; error?: unknown }) {
		busy = false;
		failure = res.data ? null : errorText(res.error);
		if (res.data) {
			take(res.data);
			await load();
		}
	}

	const params = () => ({ path: { facility_id, study_id: current!.id } });
	async function receive() {
		busy = true;
		await after(
			await api.POST('/api/v1/facilities/{facility_id}/lab/studies/{study_id}/receive', {
				params: params(),
				body: { note: given(receivedNote) }
			})
		);
	}
	async function cancel() {
		busy = true;
		await after(
			await api.POST('/api/v1/facilities/{facility_id}/lab/studies/{study_id}/cancel', {
				params: params(),
				body: { reason: cancelReason }
			})
		);
	}
</script>

<div class="flex flex-wrap items-end gap-3 print:hidden">
	<Field label="Dari" id="study-from">
		<Input id="study-from" type="date" bind:value={from} />
	</Field>
	<Field label="Sampai" id="study-to"><Input id="study-to" type="date" bind:value={to} /></Field>
	<p class="text-sm text-muted-foreground">
		Tanpa tanggal, semua spesimen yang belum dirilis tampil, berapa pun lamanya.
	</p>
</div>
<FormError message={failure} />

<div class="flex flex-wrap items-start gap-4">
	<OrderList
		orders={shown}
		selected={current?.id}
		onopen={open}
		status={(s) => t(`lab.study.status.${s.status}`)}
	>
		{#snippet detail(s)}
			{s.number} · {s.exam_name} · {s.unit_name} · {formatDay(s.ordered_at)}
		{/snippet}
	</OrderList>

	<section class="grid min-w-0 flex-[3_1_520px] gap-4">
		{#if current}
			<Card>
				<div class="flex flex-wrap items-start justify-between gap-3">
					<div class="text-sm">
						<p class="text-lg font-bold">{current.patient_name}</p>
						<p class="text-muted-foreground">
							No. RM {current.mrn} · {sexShort(current.sex)} · {current.age_years} tahun · {current.unit_name}
						</p>
						<p class="text-muted-foreground">
							{current.number} · {current.exam_name} · diminta {current.ordered_by_name},
							{formatDateTime(current.ordered_at)}
						</p>
						<p class="mt-2">
							<strong>Spesimen:</strong>
							{[current.specimen, current.site, current.method].filter(Boolean).join(', ')}
						</p>
						{#if current.preparation}
							<p>
								<strong>{kind === 'pathology' ? 'Fiksasi' : 'Antibiotik sebelumnya'}:</strong>
								{current.preparation}
							</p>
						{/if}
						{#if current.clinical_note}<p>
								<strong>Klinis:</strong>
								{current.clinical_note}
							</p>{/if}
						{#if current.received_at}
							<p class="text-muted-foreground">
								Diterima {current.received_by_name}, {formatDateTime(current.received_at)}
								{current.received_note ? ` · ${current.received_note}` : ''}
							</p>
						{/if}
					</div>
					<span class="flex gap-1">
						{#if current.priority === 'urgent'}<Badge tone="danger">Cito</Badge>{/if}
						<Badge tone={current.status === 'reported' ? 'success' : 'neutral'}>
							{t(`lab.study.status.${current.status}`)}
						</Badge>
					</span>
				</div>
			</Card>

			{#if current.status === 'ordered' && can.write}
				<Card title="Penerimaan spesimen" class="print:hidden" contentClass="grid gap-3">
					<Field label="Keadaan spesimen (opsional)" id="received-note">
						<Input id="received-note" bind:value={receivedNote} />
					</Field>
					<div><Button loading={busy} onclick={receive}>Spesimen diterima</Button></div>
				</Card>
			{/if}

			{#if current.report}
				<Card title="Hasil"><StudyReport report={current.report} /></Card>
			{/if}
			{#if current.draft}
				<Card title="Draf hasil" class="print:hidden"><StudyReport report={current.draft} /></Card>
			{/if}
			{#if (can.write || can.release) && ['received', 'reported'].includes(current.status)}
				<div class="print:hidden">
					<Button onclick={() => dialog?.start(current!)}>
						{current.status === 'reported'
							? 'Koreksi hasil'
							: current.draft
								? 'Lanjutkan hasil'
								: 'Isi hasil'}
					</Button>
				</div>
			{/if}
			{#each current.earlier_reports as r (r.written_at)}
				<Card title="Hasil sebelum koreksi" class="opacity-60 print:hidden">
					<StudyReport report={r} />
				</Card>
			{/each}

			<OrderFooter
				printLabel={current.report ? 'Cetak hasil' : undefined}
				cancellable={['ordered', 'received'].includes(current.status) && can.write}
				bind:reason={cancelReason}
				oncancel={cancel}
			/>
		{:else}
			<Empty.Root class="border bg-card">
				<Empty.Description>
					Pilih spesimen di daftar untuk menerimanya, mengisi hasil atau mencetaknya.
				</Empty.Description>
			</Empty.Root>
		{/if}
	</section>
</div>

<StudyReportDialog
	bind:this={dialog}
	onsaved={(s) => {
		take(s);
		void load();
	}}
/>
