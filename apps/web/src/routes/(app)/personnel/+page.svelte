<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Files of employees: the list, head counts by what is kept of them, and
     the papers everyone should have. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
	import { Badge, Button, Card, DataTable, Field, Input, Select, Table } from '@rosela/ui';
	import { resolve } from '$app/paths';
	import { api } from '#lib/api.js';
	import { downloadCsv, toCsv } from '#lib/browser.js';
	import FormError from '#lib/components/form-error.svelte';
	import ViewSwitch from '#lib/components/view-switch.svelte';
	import { formatDate, today } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';
	import DocumentKinds from './document-kinds.svelte';

	type Row = Schemas['PersonnelMember'];
	const views = [
		['list', 'Pegawai'],
		['counts', 'Rekap'],
		['kinds', 'Jenis berkas']
	] as const;
	const none = 'Belum diisi';
	/** What the head counts can go by. */
	const groups: [string, (r: Row) => string | null | undefined][] = [
		['Unit', (r) => r.unit_name],
		['Bidang', (r) => r.division],
		['Jabatan', (r) => r.position],
		['Kelompok jabatan', (r) => r.position_group],
		['Jenjang jabatan', (r) => r.position_level],
		['Profesi', (r) => r.profession],
		['Pendidikan', (r) => r.education && t(`hr.education.${r.education}`)],
		['Status kerja', (r) => r.employment && t(`hr.employment.${r.employment}`)],
		['Status pajak', (r) => r.tax_status && t(`hr.tax.${r.tax_status}`)],
		['Jenis kelamin', (r) => r.sex && t(`sex.${r.sex}`)],
		['Risiko kerja', (r) => r.risk_group],
		['Peran saat darurat', (r) => r.emergency_group]
	];
	let view = $state<(typeof views)[number][0]>('list');
	let rows = $state<Row[]>([]);
	let search = $state('');
	let inactive = $state('');
	let by = $state('Unit');
	let failure = $state<string | null>(null);

	$effect(() => {
		api
			.GET('/api/v1/facilities/{facility_id}/hr/personnel', {
				params: { path: { facility_id: session.facilityId! } }
			})
			.then(({ data, error }) => {
				rows = data?.items ?? [];
				failure = data ? null : errorText(error);
			});
	});

	const shown = $derived(
		rows.filter(
			(r) =>
				(inactive || r.is_active) &&
				`${r.full_name} ${r.employee_number} ${r.position ?? ''} ${r.unit_name ?? ''}`
					.toLowerCase()
					.includes(search.trim().toLowerCase())
		)
	);
	const counts = $derived.by(() => {
		const of = groups.find(([name]) => name === by)![1];
		const found: Record<string, number> = {};
		for (const r of rows.filter((r) => r.is_active)) {
			const key = of(r) || none;
			found[key] = (found[key] ?? 0) + 1;
		}
		return Object.entries(found)
			.map(([name, n]) => ({ name, n }))
			.sort((a, b) => b.n - a.n || a.name.localeCompare(b.name));
	});
	const most = $derived(Math.max(1, ...counts.map((c) => c.n)));

	/** Two months ahead, so that a renewal can still be asked for in time. */
	const soon = new Date(Date.parse(today()) + 60 * 86_400_000).toISOString().slice(0, 10);
	const permits = (r: Row) =>
		(
			[
				['STR', r.registration_until],
				['SIP', r.licence_until]
			] as const
		).filter(([, until]) => until && until <= soon);

	function exportCsv() {
		downloadCsv(
			'rekap-pegawai.csv',
			toCsv([[by, 'Pegawai'], ...counts.map((c) => [c.name, String(c.n)])])
		);
	}
</script>

<div>
	<h1 class="text-2xl font-extrabold">{t('nav.personnel')}</h1>
	<p class="text-sm text-muted-foreground">
		Pegawai baru ditambahkan di halaman Pegawai. Di sini data diri, riwayat dan berkasnya.
	</p>
</div>
<ViewSwitch {views} bind:value={view} label="Tampilan" />
<FormError message={failure} />

{#if view === 'list'}
	<div class="flex flex-wrap items-end gap-3">
		<Field label="Cari" id="search">
			<Input id="search" bind:value={search} placeholder="Nama, nomor, jabatan atau unit" />
		</Field>
		<Field label="Tampilkan" id="inactive">
			<Select id="inactive" bind:value={inactive}>
				<option value="">Yang aktif</option>
				<option value="all">Semua</option>
			</Select>
		</Field>
	</div>
	<Card>
		<DataTable
			columns={['Nama', 'Unit', 'Jabatan', 'Status kerja', 'Perlu dilengkapi']}
			rows={shown}
			empty="Tidak ada pegawai yang cocok."
		>
			{#snippet row(r)}
				<Table.Cell class="px-3 py-2">
					<a
						class="font-semibold text-primary hover:underline"
						href={resolve('/(app)/personnel/[employeeId]', { employeeId: r.id })}
					>
						{r.full_name}
					</a>
					<span class="block text-xs text-muted-foreground">{r.employee_number}</span>
				</Table.Cell>
				<Table.Cell class="px-3 py-2">{r.unit_name ?? r.division ?? '-'}</Table.Cell>
				<Table.Cell class="px-3 py-2">{r.position ?? r.profession}</Table.Cell>
				<Table.Cell class="px-3 py-2">
					{r.employment ? t(`hr.employment.${r.employment}`) : '-'}
				</Table.Cell>
				<Table.Cell class="px-3 py-2">
					<div class="flex flex-wrap gap-1">
						{#each permits(r) as [name, until] (name)}
							<Badge tone="danger">
								{name}
								{until! < today() ? 'habis' : 'sampai'}
								{formatDate(until!)}
							</Badge>
						{/each}
						{#if r.missing_documents}
							<Badge tone="neutral">{r.missing_documents} berkas belum ada</Badge>
						{/if}
					</div>
				</Table.Cell>
			{/snippet}
		</DataTable>
	</Card>
{:else if view === 'counts'}
	<Card>
		<div class="mb-4 flex flex-wrap items-end justify-between gap-3">
			<Field label="Rekap menurut" id="by">
				<Select id="by" bind:value={by}>
					{#each groups as [name] (name)}<option value={name}>{name}</option>{/each}
				</Select>
			</Field>
			<Button size="sm" variant="outline" disabled={!counts.length} onclick={exportCsv}>
				Unduh CSV
			</Button>
		</div>
		<dl class="grid gap-2 text-sm">
			{#each counts as c (c.name)}
				<div class="grid grid-cols-[minmax(0,12rem)_1fr_3rem] items-center gap-3">
					<dt class={c.name === none ? 'text-muted-foreground' : ''}>{c.name}</dt>
					<div class="h-3 rounded-full bg-muted">
						<div class="h-3 rounded-full bg-primary" style:width="{(c.n / most) * 100}%"></div>
					</div>
					<dd class="text-right font-semibold tabular-nums">{c.n}</dd>
				</div>
			{:else}
				<p class="text-muted-foreground">Belum ada pegawai aktif.</p>
			{/each}
		</dl>
	</Card>
{:else}
	<DocumentKinds />
{/if}
