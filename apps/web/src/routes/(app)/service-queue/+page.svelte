<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Queue numbers of the cashier, pharmacy and laboratory: the counter calls
     the next number, calls again, skips a number nobody came for, and marks
     it served. Numbers come from the kiosk at the unit or from "Nomor baru"
     here. Updates live when another counter or the kiosk changes the queue. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
	import { Badge, Button, Card, Field, Input, Select, Table } from '@rosela/ui';
	import { onMount } from 'svelte';
	import { api } from '#lib/api.js';
	import CallVoiceToggle from '#lib/components/call-voice-toggle.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import { connectEvents } from '#lib/events.js';
	import { formatTime } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';

	type Ticket = Schemas['ServiceTicket'];
	const facility_id = session.facilityId!;
	const UNIT_KEY = 'rosela-service-unit';
	const COUNTER_KEY = 'rosela-service-counter';
	const KINDS: Schemas['UnitKind'][] = ['cashier', 'pharmacy', 'laboratory'];

	let units = $state<Schemas['Unit'][]>([]);
	let unitId = $state('');
	let counter = $state('');
	let tickets = $state<Ticket[]>([]);
	let failure = $state<string | null>(null);
	let notice = $state<string | null>(null);
	let busy = $state<string | null>(null);

	const unit = $derived(units.find((u) => u.id === unitId));
	const waiting = $derived(tickets.filter((x) => x.status === 'waiting'));
	/** The number this counter called last and has not finished. */
	const mine = $derived(
		tickets
			.filter((x) => x.status === 'called' && (!counter.trim() || x.counter === counter.trim()))
			.sort((a, b) => (b.called_at ?? '').localeCompare(a.called_at ?? ''))[0] ?? null
	);

	async function load() {
		if (!unitId) return;
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/service-tickets', {
			params: { path: { facility_id }, query: { unit_id: unitId } }
		});
		if (data) tickets = data.items;
		else failure = errorText(error);
	}

	onMount(() => {
		counter = localStorage.getItem(COUNTER_KEY) ?? '';
		void (async () => {
			const { data } = await api.GET('/api/v1/facilities/{facility_id}/units', {
				params: { path: { facility_id } }
			});
			units = (data?.items ?? []).filter((u) => u.is_active && KINDS.includes(u.kind));
			const saved = localStorage.getItem(UNIT_KEY);
			unitId = units.find((u) => u.id === saved)?.id ?? units[0]?.id ?? '';
		})();
		return connectEvents(
			{
				onEvent: (e) => {
					if (e.name !== 'queue.changed') return;
					if ((e.data as { unit_id?: string }).unit_id === unitId) void load();
				},
				onReconnect: () => void load()
			},
			`/api/v1/facilities/${facility_id}/queue/events`
		);
	});

	$effect(() => {
		if (unitId) localStorage.setItem(UNIT_KEY, unitId);
		void load();
	});

	function saveCounter() {
		localStorage.setItem(COUNTER_KEY, counter.trim());
	}

	async function run(key: string, request: () => Promise<{ error?: unknown; data?: Ticket }>) {
		failure = null;
		notice = null;
		busy = key;
		const { error, data } = await request();
		busy = null;
		if (error) failure = errorText(error);
		await load();
		return data;
	}

	const path = (ticket_id: string) => ({ params: { path: { facility_id, ticket_id } } });
	const body = () => ({ counter: counter.trim() || undefined });

	const callNext = () =>
		run('next', () =>
			api.POST('/api/v1/facilities/{facility_id}/service-tickets/call-next', {
				params: { path: { facility_id } },
				body: { unit_id: unitId, ...body() }
			})
		);
	const call = (x: Ticket) =>
		run(`call:${x.id}`, () =>
			api.POST('/api/v1/facilities/{facility_id}/service-tickets/{ticket_id}/call', {
				...path(x.id),
				body: body()
			})
		);
	const skip = (x: Ticket) =>
		run(`skip:${x.id}`, () =>
			api.POST('/api/v1/facilities/{facility_id}/service-tickets/{ticket_id}/skip', path(x.id))
		);
	const serve = (x: Ticket) =>
		run(`serve:${x.id}`, () =>
			api.POST('/api/v1/facilities/{facility_id}/service-tickets/{ticket_id}/serve', path(x.id))
		);

	async function give() {
		const t2 = await run('new', () =>
			api.POST('/api/v1/facilities/{facility_id}/service-tickets', {
				params: { path: { facility_id } },
				body: { unit_id: unitId }
			})
		);
		if (t2) notice = t('ticket.given', { code: t2.queue_code });
	}

	const tone = (s: Ticket['status']) =>
		s === 'called'
			? 'primary'
			: s === 'served'
				? 'success'
				: s === 'skipped'
					? 'danger'
					: 'neutral';
</script>

<div class="flex flex-wrap items-end justify-between gap-4">
	<div class="grid gap-1">
		<p class="text-sm text-muted-foreground">{t('nav.service_queue')} › {unit?.name ?? ''}</p>
		<h1 class="text-3xl font-extrabold tracking-tight">
			{t('ticket.waiting', { count: waiting.length })}
		</h1>
	</div>
	<div class="flex flex-wrap gap-3">
		<Field label={t('ticket.unit')} id="unit">
			<Select id="unit" bind:value={unitId} class="min-w-52">
				{#each units as u (u.id)}<option value={u.id}>{u.name}</option>{/each}
			</Select>
		</Field>
		<Field label={t('ticket.counter')} id="counter" hint={t('ticket.counter_hint')}>
			<Input id="counter" bind:value={counter} maxlength={10} class="w-28" onchange={saveCounter} />
		</Field>
	</div>
</div>

<FormError message={failure} />
{#if notice}<p class="text-sm text-success" role="status">{notice}</p>{/if}

{#if units.length === 0}
	<Card><p class="text-sm text-muted-foreground">{t('ticket.no_units')}</p></Card>
{:else}
	{#if unit}<CallVoiceToggle {unit} />{/if}

	<section
		class="flex flex-wrap items-center justify-between gap-4 rounded-xl border border-primary/30 bg-secondary/40 p-5"
		aria-live="polite"
	>
		{#if mine}
			<div class="grid">
				<span class="text-sm text-muted-foreground">
					{t('ticket.calling')}{mine.counter ? ` · ${t('ticket.counter')} ${mine.counter}` : ''}
				</span>
				<span class="font-heading text-5xl font-extrabold text-primary tabular-nums">
					{mine.queue_code}
				</span>
				<span class="text-sm text-muted-foreground">
					{mine.patient_name ?? ''}{mine.patient_name ? ' · ' : ''}{t('ticket.call_count', {
						count: mine.call_count
					})}
				</span>
			</div>
			<div class="flex flex-wrap gap-2">
				<Button variant="outline" loading={busy === `call:${mine.id}`} onclick={() => call(mine)}>
					{t('ticket.call_again')}
				</Button>
				<Button variant="outline" loading={busy === `skip:${mine.id}`} onclick={() => skip(mine)}>
					{t('ticket.skip')}
				</Button>
				<Button loading={busy === `serve:${mine.id}`} onclick={() => serve(mine)}>
					{t('ticket.serve')}
				</Button>
			</div>
		{:else}
			<p class="text-muted-foreground">{t('ticket.none_called')}</p>
		{/if}
	</section>

	<div class="flex flex-wrap justify-end gap-2">
		<Button variant="outline" onclick={give} loading={busy === 'new'}>{t('ticket.new')}</Button>
		<Button onclick={callNext} loading={busy === 'next'} disabled={!waiting.length}>
			{waiting[0] ? t('ticket.call_next', { code: waiting[0].queue_code }) : t('ticket.empty')}
		</Button>
	</div>

	<Card>
		<div class="overflow-x-auto">
			<Table.Root class="w-full text-left text-sm">
				<Table.Header class="border-b text-muted-foreground">
					<Table.Row>
						{#each [t('ticket.number'), t('ticket.patient'), t('ticket.taken'), t('ticket.counter'), 'Status', ''] as c (c)}
							<Table.Head class="px-3 py-2 font-medium">{c}</Table.Head>
						{/each}
					</Table.Row>
				</Table.Header>
				<Table.Body class="divide-y">
					{#each tickets as x (x.id)}
						<Table.Row class="hover:bg-muted/50">
							<Table.Cell class="px-3 py-2 font-mono font-semibold">{x.queue_code}</Table.Cell>
							<Table.Cell class="px-3 py-2">
								{x.patient_name ?? '-'}
								{#if x.mrn}<span class="block text-xs text-muted-foreground">{x.mrn}</span>{/if}
							</Table.Cell>
							<Table.Cell class="px-3 py-2 tabular-nums">
								{formatTime(x.issued_at)} · {t(`ticket.source.${x.source}`)}
							</Table.Cell>
							<Table.Cell class="px-3 py-2">{x.counter ?? '-'}</Table.Cell>
							<Table.Cell class="px-3 py-2">
								<Badge tone={tone(x.status)}>{t(`ticket.status.${x.status}`)}</Badge>
							</Table.Cell>
							<Table.Cell class="px-3 py-2 text-right whitespace-nowrap">
								{#if x.status === 'waiting' || x.status === 'skipped'}
									<Button size="sm" variant="outline" onclick={() => call(x)}>
										{t('ticket.call')}
									</Button>
								{:else if x.status === 'called'}
									<Button size="sm" variant="ghost" onclick={() => skip(x)}>
										{t('ticket.skip')}
									</Button>
									<Button size="sm" variant="outline" onclick={() => serve(x)}>
										{t('ticket.serve')}
									</Button>
								{/if}
							</Table.Cell>
						</Table.Row>
					{:else}
						<Table.Row>
							<Table.Cell colspan={6} class="px-3 py-6 text-center text-muted-foreground">
								{t('ticket.none_today')}
							</Table.Cell>
						</Table.Row>
					{/each}
				</Table.Body>
			</Table.Root>
		</div>
	</Card>
{/if}
