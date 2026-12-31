<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The open order: the sample, the results against their reference, the
     validation and the printed report. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { formatDateTime, t } from '@rosela/i18n';
	import { Badge, Button, Card, Field, Table, Textarea } from '@rosela/ui';
	import OrderFooter from '#lib/components/order-footer.svelte';
	import { sexShort } from '#lib/format.js';
	import { flagTone } from '#lib/orders.js';
	import { session } from '#lib/session.svelte.js';

	let {
		current,
		busy,
		conclusion = $bindable(),
		suggestion = $bindable(),
		cancelReason = $bindable(),
		oncollect,
		onresults,
		onvalidate,
		oncancel
	}: {
		current: Schemas['LabOrder'];
		busy: boolean;
		conclusion: string;
		suggestion: string;
		cancelReason: string;
		oncollect: () => void;
		onresults: () => void;
		onvalidate: () => void;
		oncancel: () => void;
	} = $props();

	const can = {
		write: session.can('lab.result.write'),
		validate: session.can('lab.result.validate')
	};
</script>

<Card>
	<div class="flex flex-wrap items-start justify-between gap-3">
		<div>
			<p class="text-lg font-bold">{current.entry.patient_name}</p>
			<p class="text-sm text-muted-foreground">
				No. RM {current.entry.mrn} · {sexShort(current.entry.sex)} · {current.entry.age_years} tahun ·
				{current.entry.unit_name}
			</p>
			<p class="text-sm text-muted-foreground">
				{current.entry.number} · diminta {current.entry.ordered_by_name}, {formatDateTime(
					current.entry.ordered_at
				)}
			</p>
			{#if current.clinical_note}<p class="mt-1 text-sm">
					Klinis: {current.clinical_note}
				</p>{/if}
		</div>
		<span class="flex gap-1">
			{#if current.entry.priority === 'urgent'}<Badge tone="danger">Cito</Badge>{/if}
			<Badge tone={current.entry.status === 'validated' ? 'success' : 'neutral'}>
				{t(`lab.status.${current.entry.status}`)}
			</Badge>
		</span>
	</div>
	{#if current.has_critical}
		<p class="mt-3 rounded-md bg-destructive/10 px-3 py-2 text-sm font-semibold text-destructive">
			Ada nilai kritis. Hubungi dokter pengirim dan catat pelaporannya.
		</p>
	{/if}
</Card>

{#if current.entry.status === 'ordered' && can.write}
	<Card title="Pengambilan sampel" class="print:hidden">
		<p class="mb-3 text-sm text-muted-foreground">
			Sampel: {[...new Set(current.items.map((i) => t(`lab.specimen.${i.specimen}`)))].join(', ')}.
			Beri label nomor {current.entry.number} pada wadah.
		</p>
		<Button loading={busy} onclick={oncollect}>Sampel sudah diambil</Button>
	</Card>
{/if}

<Card title="Hasil pemeriksaan">
	<div class="overflow-x-auto">
		<Table.Root class="w-full text-left text-sm">
			<Table.Header class="border-b text-muted-foreground">
				<Table.Row>
					<Table.Head class="px-2 py-2 font-medium">Pemeriksaan</Table.Head>
					<Table.Head class="px-2 py-2 font-medium">Hasil</Table.Head>
					<Table.Head class="px-2 py-2 font-medium">Satuan</Table.Head>
					<Table.Head class="px-2 py-2 font-medium">Nilai rujukan</Table.Head>
				</Table.Row>
			</Table.Header>
			<Table.Body class="divide-y">
				{#each current.items as i (i.id)}
					<Table.Row class="align-top">
						<Table.Cell class="px-2 py-2">
							<span class="font-medium">{i.test_name}</span>
							<span class="block text-xs text-muted-foreground">
								{i.panel_name ? `${i.panel_name} · ` : ''}{i.section}
							</span>
						</Table.Cell>
						<Table.Cell class="grid gap-1 px-2 py-2">
							{#if i.result}
								<span>
									<Badge tone={flagTone(i.result.flag)}>
										{i.result.value_numeric ?? i.result.value_text}
										{i.result.flag === 'normal' ? '' : t(`lab.flag.${i.result.flag}`)}
									</Badge>
								</span>
								{#if i.result.note}
									<span class="text-xs">{i.result.note}</span>
								{/if}
								{#if i.result.correction_reason}
									<span class="text-xs text-muted-foreground">
										Dikoreksi: {i.result.correction_reason}
									</span>
								{/if}
								{#each i.replaced as r (r.entered_at)}
									<span class="text-xs text-muted-foreground line-through">
										{r.value_numeric ?? r.value_text}
									</span>
								{/each}
							{/if}
						</Table.Cell>
						<Table.Cell class="px-2 py-2">{i.unit ?? ''}</Table.Cell>
						<Table.Cell class="px-2 py-2 text-muted-foreground">{i.reference ?? '-'}</Table.Cell>
					</Table.Row>
				{/each}
			</Table.Body>
		</Table.Root>
	</div>
	{#if can.write && ['collected', 'resulted', 'validated'].includes(current.entry.status)}
		<Button class="mt-3 print:hidden" onclick={onresults}>
			{current.entry.status === 'validated'
				? 'Koreksi hasil'
				: current.entry.status === 'resulted'
					? 'Ubah hasil'
					: 'Isi hasil'}
		</Button>
	{/if}
	{#if current.conclusion}<p class="mt-3 text-sm">Kesan: {current.conclusion}</p>{/if}
	{#if current.suggestion}<p class="text-sm">Saran: {current.suggestion}</p>{/if}
	{#if current.validated_at}
		<p class="mt-2 text-sm text-muted-foreground">
			Divalidasi {current.validated_by_name}, {formatDateTime(current.validated_at)}
			{#if current.responsible_name}
				<span class="block">Penanggung jawab: {current.responsible_name}</span>
			{/if}
		</p>
	{/if}
</Card>

{#if current.entry.status === 'resulted' && can.validate}
	<Card title="Validasi" class="print:hidden">
		<div class="grid gap-3">
			<Field label="Kesan (opsional)" id="lab-conclusion">
				<Textarea id="lab-conclusion" bind:value={conclusion} rows={2} />
			</Field>
			<Field label="Saran (opsional)" id="lab-suggestion">
				<Textarea id="lab-suggestion" bind:value={suggestion} rows={2} />
			</Field>
			<div><Button loading={busy} onclick={onvalidate}>Validasi dan rilis hasil</Button></div>
		</div>
	</Card>
{/if}

<OrderFooter
	printLabel={current.entry.status === 'validated' ? 'Cetak hasil' : undefined}
	cancellable={!['validated', 'cancelled'].includes(current.entry.status) && can.write}
	bind:reason={cancelReason}
	{oncancel}
/>
