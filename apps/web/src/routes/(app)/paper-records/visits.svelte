<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The folders of a day's visits. A scanned patient card finds its visit. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatDateTime, t } from '@rosela/i18n';
	import { Badge, Button, Card, DataTable, Field, Input, Select, Table } from '@rosela/ui';
	import { onMount } from 'svelte';
	import { api } from '#lib/api.js';
	import FormError from '#lib/components/form-error.svelte';
	import { formatTime, today } from '#lib/format.js';
	import { allUnits } from '#lib/reference.js';
	import { listenForScans } from '#lib/scanner.js';
	import { session } from '#lib/session.svelte.js';

	type Row = Schemas['VisitFolder'];
	type Move = Schemas['FolderMove'];
	type State = 'waiting' | 'out' | 'returned' | 'missing';
	const facility_id = session.facilityId!;
	const manages = session.can('filing.folder.manage');
	const actions: Record<Move, string> = {
		sent: 'Kirim',
		received: 'Terima di poli',
		to_ward: 'Ke rawat inap',
		returned: 'Kembali ke rak',
		missing: 'Tidak ditemukan'
	};
	let day = $state(today());
	let unit_id = $state('');
	let position = $state<State | ''>('');
	let q = $state('');
	let units = $state<Schemas['Unit'][]>([]);
	let rows = $state<Row[]>([]);
	let failure = $state<string | null>(null);
	let busy = $state('');

	async function load() {
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/paper-records/visits', {
			params: {
				path: { facility_id },
				query: {
					from: day,
					to: day,
					unit_id: unit_id || undefined,
					state: position || undefined,
					q: q.trim() || undefined
				}
			}
		});
		rows = data?.items ?? [];
		failure = data ? null : errorText(error);
	}
	$effect(() => {
		void load();
	});
	onMount(() => {
		allUnits(facility_id).then((all) => (units = all));
		return listenForScans((text) => (q = text));
	});

	function put(row: Row) {
		// A folder that is back is back for all visits of the patient.
		if (row.last_move === 'returned') return load();
		rows = rows.map((r) => (r.visit_id === row.visit_id ? row : r));
	}

	async function move(r: Row, kind: Move) {
		busy = r.visit_id;
		const { data, error } = await api.POST(
			'/api/v1/facilities/{facility_id}/paper-records/visits/{visit_id}/moves',
			{ params: { path: { facility_id, visit_id: r.visit_id } }, body: { kind } }
		);
		busy = '';
		failure = data ? null : errorText(error);
		if (data) await put(data);
	}

	async function undo(r: Row) {
		busy = r.visit_id;
		const { data, error } = await api.POST(
			'/api/v1/facilities/{facility_id}/paper-records/visits/{visit_id}/moves/undo',
			{ params: { path: { facility_id, visit_id: r.visit_id } } }
		);
		busy = '';
		failure = data ? null : errorText(error);
		if (data) await load();
	}
</script>

<FormError message={failure} />
<Card>
	<div class="mb-3 flex flex-wrap items-end gap-3">
		<Field label="Tanggal kunjungan" id="day">
			<Input id="day" type="date" required bind:value={day} />
		</Field>
		<Field label="Unit" id="unit">
			<Select id="unit" bind:value={unit_id}>
				<option value="">Semua unit</option>
				{#each units as u (u.id)}<option value={u.id}>{u.name}</option>{/each}
			</Select>
		</Field>
		<Field label="Posisi" id="state">
			<Select id="state" bind:value={position}>
				<option value="">Semua</option>
				<option value="waiting">Belum dikirim</option>
				<option value="out">Sedang di luar</option>
				<option value="returned">Sudah kembali</option>
				<option value="missing">Tidak ditemukan</option>
			</Select>
		</Field>
		<Field label="Nama atau No. RM" id="q" hint="Atau pindai kartu pasien.">
			<Input id="q" bind:value={q} />
		</Field>
	</div>
	<DataTable
		columns={['Pasien', 'Unit', 'Daftar', 'Rak', 'Posisi', '']}
		{rows}
		empty="Tidak ada kunjungan yang cocok."
	>
		{#snippet row(r)}
			<Table.Cell class="px-3 py-2">
				<p class="font-medium">{r.full_name}</p>
				<p class="text-xs text-muted-foreground">{r.mrn}</p>
			</Table.Cell>
			<Table.Cell class="px-3 py-2">
				{r.unit}
				<p class="text-xs text-muted-foreground">{t(`payer.${r.payer}`)}</p>
			</Table.Cell>
			<Table.Cell class="px-3 py-2">{formatTime(r.registered_at)}</Table.Cell>
			<Table.Cell class="px-3 py-2 whitespace-normal">
				{r.place ?? '-'}
				{#if r.folder_status === 'destroyed'}
					<p class="text-xs text-destructive">Berkas lama sudah dimusnahkan</p>
				{:else if r.folder_status === 'inactive'}
					<p class="text-xs text-muted-foreground">Inaktif</p>
				{/if}
			</Table.Cell>
			<Table.Cell class="px-3 py-2 whitespace-normal">
				{#if r.last_move}
					<Badge
						tone={r.last_move === 'missing'
							? 'danger'
							: r.last_move === 'returned'
								? 'success'
								: 'primary'}
					>
						{t(`filing.move.${r.last_move}`)}
					</Badge>
					<p class="text-xs text-muted-foreground">
						{formatDateTime(r.last_at!)}, {r.last_by}
						{#if r.prepare_minutes != null}· siap dalam {r.prepare_minutes} menit{/if}
					</p>
				{:else}
					<Badge>Belum dikirim</Badge>
				{/if}
				{#if r.borrower}<p class="text-xs text-destructive">Dipinjam {r.borrower}</p>{/if}
			</Table.Cell>
			<Table.Cell class="px-3 py-2">
				{#if manages}
					<div class="flex flex-wrap justify-end gap-1.5">
						{#each r.next as kind, i (kind)}
							<Button
								size="sm"
								variant={i === 0 ? 'default' : 'outline'}
								disabled={busy === r.visit_id}
								onclick={() => move(r, kind)}
							>
								{actions[kind]}
							</Button>
						{/each}
						{#if r.last_move}
							<Button
								size="sm"
								variant="ghost"
								disabled={busy === r.visit_id}
								onclick={() => undo(r)}
							>
								Urungkan
							</Button>
						{/if}
					</div>
				{/if}
			</Table.Cell>
		{/snippet}
	</DataTable>
</Card>
