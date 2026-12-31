<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Repairs and other work, with the next step for technicians. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatDateTime, formatRupiah, t } from '@rosela/i18n';
	import {
		Badge,
		Button,
		Checkbox,
		DataTable,
		Dialog,
		Field,
		Input,
		Select,
		Table,
		Textarea
	} from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import { given } from '#lib/forms.js';
	import { session } from '#lib/session.svelte.js';

	let { work, onchange }: { work: Schemas['AssetWork'][]; onchange: () => void } = $props();

	const facility_id = session.facilityId!;
	const canManage = session.can('asset.work.manage');
	let finishing = $state(false);
	let current = $state<Schemas['AssetWork'] | null>(null);
	const blank = {
		status: 'done' as Schemas['AssetWorkStatus'],
		outside: false,
		done_by: '',
		cost: '',
		result: '',
		condition: '' as Schemas['AssetCondition'] | ''
	};
	let form = $state({ ...blank });
	let failure = $state<string | null>(null);
	let busy = $state(false);

	async function update(id: string, body: Schemas['AssetWorkUpdate']) {
		busy = true;
		const { error } = await api.POST('/api/v1/facilities/{facility_id}/asset-work/{work_id}', {
			params: { path: { facility_id, work_id: id } },
			body
		});
		busy = false;
		failure = error ? errorText(error) : null;
		if (!error) {
			finishing = false;
			onchange();
		}
	}
	function finish(w: Schemas['AssetWork']) {
		current = w;
		form = { ...blank, done_by: session.me?.display_name ?? '' };
		failure = null;
		finishing = true;
	}
	const tone = (s: Schemas['AssetWorkStatus']) =>
		s === 'requested' ? 'primary' : s === 'not_possible' ? 'danger' : 'neutral';
</script>

<DataTable
	columns={['Nomor', 'Pekerjaan', 'Status', 'Hasil', '']}
	rows={work}
	empty="Belum ada pekerjaan."
>
	{#snippet row(w)}
		<Table.Cell class="px-3 py-2">
			<span class="font-semibold">{w.number}</span>
			<span class="block text-xs text-muted-foreground">
				{formatDateTime(w.requested_at)} · {w.requested_by_name}
			</span>
		</Table.Cell>
		<Table.Cell class="px-3 py-2">
			<span class="font-semibold">{t(`asset.work_kind.${w.kind}`)}: {w.subject}</span>
			<span class="block text-xs text-muted-foreground">
				{[w.asset_number, w.unit_name].filter(Boolean).join(' · ')}
			</span>
			<span class="block text-sm whitespace-pre-line">{w.description}</span>
		</Table.Cell>
		<Table.Cell class="px-3 py-2">
			<Badge tone={tone(w.status)}>{t(`asset.work_status.${w.status}`)}</Badge>
			{#if w.urgent}<Badge tone="danger">Segera</Badge>{/if}
		</Table.Cell>
		<Table.Cell class="px-3 py-2 text-sm">
			<span class="whitespace-pre-line">{w.result ?? ''}</span>
			{#if w.finished_at}
				<span class="block text-xs text-muted-foreground">
					{w.done_by} · {formatDateTime(w.finished_at)}{w.cost ? ` · ${formatRupiah(w.cost)}` : ''}
				</span>
			{/if}
		</Table.Cell>
		<Table.Cell class="px-3 py-2 print:hidden">
			{#if canManage && (w.status === 'requested' || w.status === 'in_progress')}
				<div class="flex flex-wrap gap-1">
					{#if w.status === 'requested'}
						<Button
							size="sm"
							variant="outline"
							loading={busy}
							onclick={() => update(w.id, { status: 'in_progress', outside: false })}
						>
							Mulai
						</Button>
					{/if}
					<Button size="sm" onclick={() => finish(w)}>Selesaikan</Button>
				</div>
			{/if}
		</Table.Cell>
	{/snippet}
</DataTable>

<Dialog
	bind:open={finishing}
	title="{current ? t(`asset.work_kind.${current.kind}`) : ''}: {current?.subject ?? ''}"
	error={failure}
	size="sm"
>
	<form
		class="grid gap-4"
		onsubmit={(e) => {
			e.preventDefault();
			if (!current) return;
			void update(current.id, {
				status: form.status,
				outside: form.outside,
				done_by: given(form.done_by),
				cost: given(String(form.cost)),
				result: given(form.result),
				condition: form.condition || undefined
			});
		}}
	>
		<Field label="Status" id="finish-status">
			<Select id="finish-status" bind:value={form.status}>
				{#each ['done', 'not_possible', 'cancelled'] as const as s (s)}
					<option value={s}>{t(`asset.work_status.${s}`)}</option>
				{/each}
			</Select>
		</Field>
		<Field label="Dikerjakan oleh" id="finish-by">
			<Input id="finish-by" bind:value={form.done_by} required={form.status !== 'cancelled'} />
		</Field>
		<label class="flex items-center gap-2 text-sm">
			<Checkbox bind:checked={form.outside} />
			Dikerjakan pihak luar
		</label>
		<Field label="Biaya (Rp, opsional)" id="finish-cost">
			<Input id="finish-cost" type="number" min="0" step="0.01" bind:value={form.cost} />
		</Field>
		<Field label="Hasil" id="finish-result">
			<Textarea
				id="finish-result"
				rows={3}
				bind:value={form.result}
				required={form.status !== 'cancelled'}
			/>
		</Field>
		{#if current?.asset_id}
			<Field label="Kondisi setelahnya" id="finish-condition">
				<Select id="finish-condition" bind:value={form.condition}>
					<option value="">Tidak berubah</option>
					{#each ['good', 'minor_damage', 'broken'] as const as c (c)}
						<option value={c}>{t(`asset.condition.${c}`)}</option>
					{/each}
				</Select>
			</Field>
		{/if}
		<FormActions loading={busy} oncancel={() => (finishing = false)} />
	</form>
</Dialog>
