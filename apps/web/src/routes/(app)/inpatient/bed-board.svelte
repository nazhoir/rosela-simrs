<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The bed board: every bed by room, with who is in it. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { t } from '@rosela/i18n';
	import { Badge, Button, Card } from '@rosela/ui';
	import { sexShort } from '#lib/format.js';

	type BoardBed = Schemas['BoardBed'];
	let {
		beds,
		selected,
		canAdmit,
		onopen,
		oncleaned
	}: {
		beds: BoardBed[];
		/** The visit that is open. */
		selected: string | undefined;
		canAdmit: boolean;
		onopen: (visitId: string) => void;
		oncleaned: (bed: BoardBed) => void;
	} = $props();

	const statusTone = (s: Schemas['BedStatus']) =>
		s === 'available' ? 'success' : s === 'occupied' ? 'primary' : 'neutral';

	const rooms = $derived.by(() => {
		const byRoom: Record<string, { name: string; unit: string; beds: BoardBed[] }> = {};
		for (const b of beds) {
			const r = (byRoom[b.room_id] ??= {
				name: `${b.room_name} · ${t(`care_class.${b.care_class}`)}`,
				unit: b.unit_name,
				beds: []
			});
			r.beds.push(b);
		}
		return Object.entries(byRoom);
	});
</script>

{#each rooms as [roomId, r] (roomId)}
	<Card>
		<div class="mb-2 flex items-baseline justify-between gap-2">
			<p class="font-semibold">{r.name}</p>
			<p class="text-xs text-muted-foreground">{r.unit}</p>
		</div>
		<ul class="grid grid-cols-[repeat(auto-fill,minmax(150px,1fr))] gap-2">
			{#each r.beds as b (b.bed_id)}
				<li>
					{#if b.occupant}
						<Button
							variant="outline"
							class="h-auto justify-stretch text-left font-normal whitespace-normal grid w-full gap-0.5 rounded-lg border border-primary/40 bg-primary/5 p-2 text-left text-sm hover:bg-primary/10 {selected ===
							b.occupant.visit_id
								? 'ring-2 ring-primary'
								: ''}"
							onclick={() => onopen(b.occupant!.visit_id)}
						>
							<span class="flex items-center justify-between">
								<span class="font-mono font-semibold">{b.bed_code}</span>
								<span class="text-xs text-muted-foreground">
									hari ke-{b.occupant.length_of_stay}
								</span>
							</span>
							<span class="truncate font-semibold">{b.occupant.patient_name}</span>
							<span class="truncate text-xs text-muted-foreground">
								{b.occupant.mrn} · {sexShort(b.occupant.sex)} · {b.occupant.attending_name}
							</span>
						</Button>
					{:else}
						<div class="grid gap-1 rounded-lg border p-2 text-sm">
							<span class="flex items-center justify-between">
								<span class="font-mono font-semibold">{b.bed_code}</span>
								<Badge tone={statusTone(b.status)}>{t(`bed.status.${b.status}`)}</Badge>
							</span>
							{#if b.status === 'cleaning' && canAdmit}
								<Button size="sm" variant="outline" onclick={() => oncleaned(b)}>
									Siap dipakai
								</Button>
							{/if}
						</div>
					{/if}
				</li>
			{/each}
		</ul>
	</Card>
{:else}
	<Card><p class="text-sm text-muted-foreground">Belum ada tempat tidur.</p></Card>
{/each}
