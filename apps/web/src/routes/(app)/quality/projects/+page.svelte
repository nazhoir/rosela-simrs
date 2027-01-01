<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Building work: every project with the class of its risk, how well the
     rules are kept, when the next round is due, and how contractors did. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
	import { Badge, Button, Card, DataTable, Field, Select, Table } from '@rosela/ui';
	import { resolve } from '$app/paths';
	import { api } from '#lib/api.js';
	import { levelTone } from '#lib/clinical-forms.js';
	import FormError from '#lib/components/form-error.svelte';
	import ViewSwitch from '#lib/components/view-switch.svelte';
	import { formatDate } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';
	import ProjectDialog from './project-dialog.svelte';

	type Row = Schemas['Project'];
	const facility_id = session.facilityId!;
	const canManage = session.can('quality.record.manage');
	const canRecord = session.can('quality.record.create');
	const views = [
		['projects', 'Proyek'],
		['contractors', 'Kontraktor']
	] as const;
	const statuses = ['planned', 'running', 'stopped', 'finished'] as const;
	const tones = {
		planned: 'neutral',
		running: 'primary',
		stopped: 'danger',
		finished: 'success'
	} as const;
	/** The forms of a project, in the order they are filled. */
	const forms = [
		['pcra', 'PCRA'],
		['icra', 'ICRA'],
		['pcra_monitoring', 'Pantau K3'],
		['icra_monitoring', 'Pantau PPI'],
		['pcra_closing', 'Evaluasi akhir K3'],
		['icra_closing', 'Evaluasi akhir PPI']
	] as const;

	let view = $state<(typeof views)[number][0]>('projects');
	let status = $state('');
	let rows = $state<Row[]>([]);
	let editing = $state<Row | 'new' | null>(null);
	let failure = $state<string | null>(null);

	async function load() {
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/quality/projects', {
			params: { path: { facility_id } }
		});
		rows = data?.items ?? [];
		failure = data ? null : errorText(error);
	}
	$effect(() => {
		void load();
	});

	const shown = $derived(rows.filter((r) => !status || r.status === status));
	const due = $derived(rows.filter((r) => r.icra_rounds.overdue || r.pcra_rounds.overdue).length);
	const percent = (v: number | null | undefined) => (v == null ? '-' : `${Math.round(v)}%`);
	/** What rounds found, averaged over the projects of a contractor. */
	const contractors = $derived.by(() => {
		const names = [...new Set(rows.map((r) => r.contractor ?? 'Dikerjakan sendiri'))];
		const mean = (values: (number | null | undefined)[]) => {
			const known = values.filter((v) => v != null);
			return known.length ? known.reduce((s, v) => s + v, 0) / known.length : null;
		};
		return names.map((id) => {
			const own = rows.filter((r) => (r.contractor ?? 'Dikerjakan sendiri') === id);
			return {
				id,
				projects: own.length,
				running: own.filter((r) => r.status === 'running').length,
				rounds: own.reduce((s, r) => s + r.icra_rounds.count + r.pcra_rounds.count, 0),
				pcra: mean(own.map((r) => r.pcra_rounds.compliance)),
				icra: mean(own.map((r) => r.icra_rounds.compliance))
			};
		});
	});
</script>

{#snippet rounds(r: Schemas['ProjectRounds'])}
	<span class="font-semibold tabular-nums">{percent(r.compliance)}</span>
	<span class="text-xs text-muted-foreground">dari {r.count} pemantauan</span>
	{#if r.next_on}
		<Badge tone={r.overdue ? 'danger' : 'neutral'}>
			{r.overdue ? 'Terlambat sejak' : 'Berikutnya'}
			{formatDate(r.next_on)}
		</Badge>
	{/if}
{/snippet}

<div class="flex flex-wrap items-start justify-between gap-3">
	<div>
		<h1 class="text-2xl font-extrabold">Proyek pembangunan dan renovasi</h1>
		<p class="text-sm text-muted-foreground">
			Pengkajian risiko pra konstruksi (PCRA) dan pengendalian infeksi (ICRA).
			{#if due}<strong>{due} proyek perlu dipantau.</strong>{/if}
		</p>
	</div>
	<div class="flex flex-wrap gap-2">
		<Button variant="outline" href={resolve('/(app)/quality')}>Mutu dan keselamatan</Button>
		{#if canManage}<Button onclick={() => (editing = 'new')}>Tambah proyek</Button>{/if}
	</div>
</div>
<ViewSwitch {views} bind:value={view} label="Tampilan" />
<FormError message={failure} />

{#if view === 'projects'}
	<div class="flex flex-wrap items-end gap-3">
		<Field label="Status" id="status">
			<Select id="status" bind:value={status}>
				<option value="">Semua</option>
				{#each statuses as s (s)}
					<option value={s}>{t(`quality.project.status.${s}`)}</option>
				{/each}
			</Select>
		</Field>
	</div>
	{#each shown as p (p.id)}
		<Card title={p.name}>
			<div class="grid gap-3 text-sm">
				<p class="flex flex-wrap items-center gap-2">
					<Badge tone={tones[p.status]}>{t(`quality.project.status.${p.status}`)}</Badge>
					<span>
						{[
							p.location,
							p.unit_name,
							p.contractor,
							`${formatDate(p.starts_on)}${p.ends_on ? ` sampai ${formatDate(p.ends_on)}` : ''}`
						]
							.filter(Boolean)
							.join(' · ')}
					</span>
				</p>
				<dl class="grid gap-3 sm:grid-cols-2">
					<div class="grid gap-1 rounded-lg border p-3">
						<dt class="font-semibold">Keselamatan (PCRA)</dt>
						<dd class="flex flex-wrap items-center gap-2">
							{#if p.pcra}
								<Badge tone={levelTone(p.pcra_level)}>{p.pcra}</Badge>
							{:else}
								<span class="text-muted-foreground">Belum dikaji</span>
							{/if}
						</dd>
						<dd class="flex flex-wrap items-center gap-2">{@render rounds(p.pcra_rounds)}</dd>
						{#if p.pcra_closing}<dd>{p.pcra_closing}</dd>{/if}
					</div>
					<div class="grid gap-1 rounded-lg border p-3">
						<dt class="font-semibold">Infeksi (ICRA)</dt>
						<dd class="flex flex-wrap items-center gap-2">
							{#if p.icra}
								<Badge tone={levelTone(p.icra_level)}>{p.icra}</Badge>
							{:else}
								<span class="text-muted-foreground">Belum dikaji</span>
							{/if}
						</dd>
						<dd class="flex flex-wrap items-center gap-2">{@render rounds(p.icra_rounds)}</dd>
						{#if p.icra_closing}<dd>{p.icra_closing}</dd>{/if}
					</div>
				</dl>
				{#if p.note}<p class="whitespace-pre-line">{p.note}</p>{/if}
				<div class="flex flex-wrap gap-2">
					{#if canRecord && p.status !== 'finished'}
						{#each forms as [code, label] (code)}
							<Button
								size="sm"
								variant="outline"
								href={`${resolve('/(app)/quality/new/[code]', { code })}?project=${p.id}`}
							>
								{label}
							</Button>
						{/each}
					{/if}
					{#if canManage}
						<Button size="sm" variant="ghost" onclick={() => (editing = p)}>Ubah</Button>
					{/if}
				</div>
			</div>
		</Card>
	{:else}
		<Card><p class="text-sm text-muted-foreground">Belum ada proyek.</p></Card>
	{/each}
{:else}
	<Card>
		<DataTable
			columns={['Kontraktor', 'Proyek', 'Berjalan', 'Pemantauan', 'Kepatuhan K3', 'Kepatuhan PPI']}
			rows={contractors}
			empty="Belum ada proyek."
		>
			{#snippet row(c)}
				<Table.Cell class="px-3 py-2 font-medium">{c.id}</Table.Cell>
				<Table.Cell class="px-3 py-2 tabular-nums">{c.projects}</Table.Cell>
				<Table.Cell class="px-3 py-2 tabular-nums">{c.running}</Table.Cell>
				<Table.Cell class="px-3 py-2 tabular-nums">{c.rounds}</Table.Cell>
				<Table.Cell class="px-3 py-2 tabular-nums">{percent(c.pcra)}</Table.Cell>
				<Table.Cell class="px-3 py-2 tabular-nums">{percent(c.icra)}</Table.Cell>
			{/snippet}
		</DataTable>
	</Card>
{/if}

{#if editing}
	<ProjectDialog
		project={editing === 'new' ? null : editing}
		onclose={() => (editing = null)}
		saved={load}
	/>
{/if}
