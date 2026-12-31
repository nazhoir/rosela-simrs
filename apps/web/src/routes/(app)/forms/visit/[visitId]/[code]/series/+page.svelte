<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The records of one repeated form at a visit as a table over time, with
     the totals of each day. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatDateTime } from '@rosela/i18n';
	import { Badge, Button, Card, Table } from '@rosela/ui';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { api } from '#lib/api.js';
	import { answerText, dailyTotals, levelTone, showNumber } from '#lib/clinical-forms.js';
	import FormError from '#lib/components/form-error.svelte';
	import { dayOf, formatDate, sexShort } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';

	const facility_id = session.facilityId!;
	const visitId = $derived(page.params.visitId!);
	const code = $derived(page.params.code!);
	let series = $state<Schemas['FormSeries'] | null>(null);
	let record = $state<Schemas['ClinicalRecord'] | null>(null);
	let failure = $state<string | null>(null);

	$effect(() => {
		const path = { facility_id, visit_id: visitId };
		void Promise.all([
			api.GET('/api/v1/facilities/{facility_id}/visits/{visit_id}/forms/{code}/series', {
				params: { path: { ...path, code } }
			}),
			api.GET('/api/v1/facilities/{facility_id}/visits/{visit_id}/record', { params: { path } })
		]).then(([s, r]) => {
			series = s.data ?? null;
			record = r.data ?? null;
			failure = s.data && r.data ? null : errorText(s.error ?? r.error);
		});
	});

	const items = $derived((series?.definition.sections ?? []).flatMap((s) => s.items));
	const entries = $derived(series?.entries ?? []);
	/** Questions answered at least once. */
	const rows = $derived(items.filter((i) => entries.some((e) => i.id in e.answers)));
	const scores = $derived(series?.definition.scores ?? []);
	const days = $derived(dailyTotals(items, entries, dayOf));
</script>

<FormError message={failure} />
{#if series && record}
	<div class="flex flex-wrap items-start justify-between gap-3">
		<div class="grid gap-1">
			<h1 class="text-2xl font-extrabold">{series.definition.title}</h1>
			<p class="text-sm text-muted-foreground">
				{record.patient.full_name} · No. RM {record.patient.mrn} · {sexShort(record.patient.sex)} ·
				{record.visit.age_years} th · {record.visit.unit_name}, {formatDate(
					record.visit.visit_date
				)}
			</p>
		</div>
		<div class="flex flex-wrap gap-2 print:hidden">
			{#if record.editable && session.can('emr.form.record')}
				<Button href={resolve('/(app)/forms/visit/[visitId]/[code]', { visitId, code })}>
					Catat lagi
				</Button>
			{/if}
			<Button variant="outline" onclick={() => window.print()}>Cetak</Button>
			<Button variant="outline" href={resolve('/(app)/forms/visit/[visitId]', { visitId })}>
				Formulir kunjungan ini
			</Button>
		</div>
	</div>
	<Card title="Catatan dari waktu ke waktu">
		{#if entries.length === 0}
			<p class="text-sm text-muted-foreground">Belum ada catatan yang ditandatangani.</p>
		{:else}
			<Table.Root class="text-left text-sm">
				<Table.Header>
					<Table.Row>
						<Table.Head class="sticky left-0 bg-card px-3 py-2">Waktu</Table.Head>
						{#each entries as e (e.id)}
							<Table.Head class="px-3 py-2 whitespace-nowrap">
								<a
									class="text-primary underline"
									href={resolve('/(app)/forms/[formId]', { formId: e.id })}
								>
									{formatDateTime(e.observed_at)}
								</a>
								<span class="block text-xs font-normal text-muted-foreground">{e.author_name}</span>
							</Table.Head>
						{/each}
					</Table.Row>
				</Table.Header>
				<Table.Body>
					{#each scores as s (s.id)}
						<Table.Row>
							<Table.Cell class="sticky left-0 bg-card px-3 py-1.5 font-semibold">
								{s.label}
							</Table.Cell>
							{#each entries as e (e.id)}
								<Table.Cell class="px-3 py-1.5 font-semibold tabular-nums">
									{e.result.scores.find((x) => x.id === s.id)?.value ?? '-'}
								</Table.Cell>
							{/each}
						</Table.Row>
					{/each}
					{#if entries.some((e) => e.result.conclusion || e.result.alerts.length)}
						<Table.Row>
							<Table.Cell class="sticky left-0 bg-card px-3 py-1.5 font-semibold">Hasil</Table.Cell>
							{#each entries as e (e.id)}
								<Table.Cell class="px-3 py-1.5">
									<span class="flex flex-wrap gap-1">
										{#each [e.result.conclusion, ...e.result.alerts] as o, n (n)}
											{#if o}<Badge tone={levelTone(o.level)}>{o.label}</Badge>{/if}
										{/each}
									</span>
								</Table.Cell>
							{/each}
						</Table.Row>
					{/if}
					{#each rows as item (item.id)}
						<Table.Row>
							<Table.Cell class="sticky left-0 bg-card px-3 py-1.5 text-muted-foreground">
								{item.unit ? `${item.label}, ${item.unit}` : item.label}
							</Table.Cell>
							{#each entries as e (e.id)}
								<Table.Cell class="px-3 py-1.5 whitespace-pre-line tabular-nums">
									{answerText({ ...item, unit: undefined }, e.answers[item.id])}
								</Table.Cell>
							{/each}
						</Table.Row>
					{/each}
				</Table.Body>
			</Table.Root>
		{/if}
	</Card>
	{#if days.length > 0}
		<Card title="Jumlah per hari" description="Dari pukul 00.00 sampai 24.00.">
			<dl class="grid gap-2 text-sm">
				{#each days as d (d.day)}
					<div class="flex flex-wrap gap-x-6 gap-y-1 border-b pb-2 last:border-0">
						<dt class="font-medium">{formatDate(d.day)}</dt>
						{#each d.totals as x (x.item.id)}
							<dd class="tabular-nums">
								{x.item.label}: <strong>{showNumber(x.value)}</strong>
								{x.item.unit}
							</dd>
						{/each}
					</div>
				{/each}
			</dl>
		</Card>
	{/if}
{:else if !failure}
	<p class="text-muted-foreground">Memuat…</p>
{/if}
