<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The kitchen's list for one meal: who gets which diet, and what became of
     the tray. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { t } from '@rosela/i18n';
	import { Badge, Button, Select, Table } from '@rosela/ui';
	import { sexShort } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';

	type Entry = Schemas['MealListEntry'];
	let {
		entries,
		busy,
		onopen,
		onserve,
		onintake
	}: {
		entries: Entry[];
		busy: boolean;
		onopen: (visitId: string) => void;
		onserve: (entry: Entry, status: Schemas['MealStatus']) => void;
		onintake: (entry: Entry, intake: string) => void;
	} = $props();

	const canServe = session.can('nutrition.meal.serve');
	const intakes: Schemas['Intake'][] = ['none', 'quarter', 'half', 'three_quarters', 'all'];
</script>

<Table.Root class="w-full text-sm">
	<Table.Header class="text-left text-xs text-muted-foreground">
		<Table.Row>
			<Table.Head class="px-2 py-1">Pasien</Table.Head>
			<Table.Head class="px-2 py-1">Tempat</Table.Head>
			<Table.Head class="px-2 py-1">Diet</Table.Head>
			<Table.Head class="px-2 py-1 print:hidden">Penyajian</Table.Head>
		</Table.Row>
	</Table.Header>
	<Table.Body>
		{#each entries as e (e.visit_id)}
			<Table.Row class="border-t align-top">
				<Table.Cell class="px-2 py-2">
					<Button
						variant="link"
						class="LINK text-foreground text-left font-semibold hover:underline"
						onclick={() => onopen(e.visit_id)}
					>
						{e.patient_name}
					</Button>
					<p class="text-xs text-muted-foreground">
						{e.mrn} · {sexShort(e.sex)} · {e.age_years} tahun
					</p>
					{#if e.at_risk}<Badge tone="danger">Risiko malnutrisi</Badge>{/if}
				</Table.Cell>
				<Table.Cell class="px-2 py-2">
					{e.ward_name}<br />
					<span class="text-xs text-muted-foreground">
						{e.room_name ?? '-'}
						{e.bed_code ?? ''}
					</span>
				</Table.Cell>
				<Table.Cell class="px-2 py-2">
					{#if e.diet_name}
						<span class="font-medium">{e.diet_name}</span>
						{#if e.restrictions}<p class="text-xs text-destructive">{e.restrictions}</p>{/if}
						{#if e.diet_note}<p class="text-xs text-muted-foreground">{e.diet_note}</p>{/if}
					{:else}
						<span class="text-muted-foreground">Belum ada diet</span>
					{/if}
				</Table.Cell>
				<Table.Cell class="px-2 py-2 print:hidden">
					{#if e.status}
						<Badge tone={e.status === 'served' ? 'success' : 'neutral'}>
							{t(`meal.status.${e.status}`)}
						</Badge>
					{/if}
					{#if canServe && e.diet_id}
						<div class="mt-1 flex flex-wrap gap-1">
							{#if e.diet_kind !== 'nil_by_mouth'}
								<Button
									size="sm"
									variant="outline"
									disabled={busy}
									onclick={() => onserve(e, 'served')}
								>
									Disajikan
								</Button>
								<Button
									size="sm"
									variant="ghost"
									disabled={busy}
									onclick={() => onserve(e, 'refused')}
								>
									Ditolak
								</Button>
							{/if}
							<Button
								size="sm"
								variant="ghost"
								disabled={busy}
								onclick={() => onserve(e, 'not_served')}
							>
								Tidak disajikan
							</Button>
						</div>
						{#if e.status === 'served'}
							<Select
								class="mt-1"
								aria-label="Sisa makanan"
								value={e.intake ?? ''}
								onchange={(ev: Event) => onintake(e, (ev.target as HTMLSelectElement).value)}
							>
								<option value="">Habis berapa?</option>
								{#each intakes as i (i)}<option value={i}>
										{t(`meal.intake.${i}`)}
									</option>{/each}
							</Select>
						{/if}
					{/if}
				</Table.Cell>
			</Table.Row>
		{:else}
			<Table.Row>
				<Table.Cell colspan={4} class="px-2 py-6 text-center text-muted-foreground">
					Tidak ada pasien rawat inap pada tanggal ini.
				</Table.Cell>
			</Table.Row>
		{/each}
	</Table.Body>
</Table.Root>
