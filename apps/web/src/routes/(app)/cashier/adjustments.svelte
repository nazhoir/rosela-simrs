<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Extra charges and discounts of a visit that was not paid yet. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatRupiah, t } from '@rosela/i18n';
	import { Button, Card, Field, Input, Select } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormError from '#lib/components/form-error.svelte';
	import { session } from '#lib/session.svelte.js';
	import { rupiahInput } from './money.js';

	let { visit_id, onchange }: { visit_id: string; onchange: () => void } = $props();

	const facility_id = session.facilityId!;
	const path = $derived({ facility_id, visit_id });
	let items = $state<Schemas['Adjustment'][]>([]);
	let kind = $state<Schemas['AdjustmentKind']>('extra');
	let description = $state('');
	let amount = $state('');
	let failure = $state<string | null>(null);
	let busy = $state(false);

	$effect(() => {
		api
			.GET('/api/v1/facilities/{facility_id}/visits/{visit_id}/adjustments', { params: { path } })
			.then(({ data }) => (items = data?.items ?? []));
	});

	async function add(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const { data, error } = await api.POST(
			'/api/v1/facilities/{facility_id}/visits/{visit_id}/adjustments',
			{ params: { path }, body: { kind, description, amount: rupiahInput(amount) } }
		);
		busy = false;
		failure = data ? null : errorText(error);
		if (!data) return;
		items = data.items;
		description = '';
		amount = '';
		onchange();
	}

	async function remove(id: string) {
		const { data, error } = await api.DELETE(
			'/api/v1/facilities/{facility_id}/visits/{visit_id}/adjustments/{adjustment_id}',
			{ params: { path: { ...path, adjustment_id: id } } }
		);
		failure = data ? null : errorText(error);
		if (!data) return;
		items = data.items;
		onchange();
	}
</script>

<Card title="Biaya tambahan dan potongan" class="print:hidden">
	<div class="grid gap-3">
		{#each items as a (a.id)}
			<div class="flex flex-wrap items-center justify-between gap-2 text-sm">
				<span>
					<strong>{a.description}</strong>
					<span class="block text-xs text-muted-foreground">
						{t(`adjustment.${a.kind}`)} · {a.created_by_name}
					</span>
				</span>
				<span class="flex items-center gap-2 tabular-nums">
					{a.kind === 'discount' ? '-' : ''}{formatRupiah(a.amount)}
					<Button
						size="sm"
						variant="ghost"
						aria-label="Hapus {a.description}"
						onclick={() => remove(a.id)}
					>
						Hapus
					</Button>
				</span>
			</div>
		{/each}
		<form class="grid gap-3 sm:grid-cols-[10rem_1fr_10rem_auto] sm:items-end" onsubmit={add}>
			<Field label="Jenis" id="adjustment-kind">
				<Select id="adjustment-kind" bind:value={kind}>
					<option value="extra">{t('adjustment.extra')}</option>
					<option value="discount">{t('adjustment.discount')}</option>
				</Select>
			</Field>
			<Field label="Untuk apa" id="adjustment-description">
				<Input id="adjustment-description" bind:value={description} required />
			</Field>
			<Field label="Nominal (Rp)" id="adjustment-amount">
				<Input id="adjustment-amount" bind:value={amount} inputmode="decimal" required />
			</Field>
			<Button type="submit" variant="outline" loading={busy}>Tambah</Button>
		</form>
		<FormError message={failure} />
	</div>
</Card>
