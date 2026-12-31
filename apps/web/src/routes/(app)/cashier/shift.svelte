<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The cashier's own shift: opening cash, what there should be in the
     drawer now, and the count at the end. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatDateTime, formatRupiah, t } from '@rosela/i18n';
	import { Button, Dialog, Field, Input } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import { session } from '#lib/session.svelte.js';
	import { rupiahInput, rupiahValue } from './money.js';

	const facility_id = session.facilityId!;
	const params = { path: { facility_id } };
	let shift = $state<Schemas['CashierShift'] | null>(null);
	let loaded = $state(false);
	let open = $state(false);
	let cash = $state('');
	let note = $state('');
	let failure = $state<string | null>(null);
	let busy = $state(false);
	const difference = $derived(
		shift && cash.trim() ? rupiahValue(cash) - Number(shift.expected_cash) : 0
	);

	async function load() {
		const { data } = await api.GET('/api/v1/facilities/{facility_id}/cashier-shifts/current', {
			params
		});
		shift = data?.shift ?? null;
		loaded = !!data;
	}
	$effect(() => {
		void load();
	});

	async function start() {
		await load();
		cash = '';
		note = '';
		failure = null;
		open = true;
	}

	async function save(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const { error } = shift
			? await api.POST('/api/v1/facilities/{facility_id}/cashier-shifts/close', {
					params,
					body: { counted_cash: rupiahInput(cash), note: note || undefined }
				})
			: await api.POST('/api/v1/facilities/{facility_id}/cashier-shifts/open', {
					params,
					body: { opening_cash: rupiahInput(cash) }
				});
		busy = false;
		failure = error ? errorText(error) : null;
		if (error) return;
		open = false;
		await load();
	}
</script>

{#if loaded}
	<Button size="sm" variant="outline" onclick={start}>
		{shift ? 'Tutup shift' : 'Buka shift'}
	</Button>
{/if}

<Dialog
	bind:open
	title={shift ? 'Tutup shift kasir' : 'Buka shift kasir'}
	error={failure}
	size="sm"
>
	<form class="grid gap-4" onsubmit={save}>
		{#if shift}
			<p class="text-sm text-muted-foreground">Dibuka {formatDateTime(shift.opened_at)}</p>
			<dl class="grid gap-1 text-sm">
				<div class="flex justify-between gap-3">
					<dt>Uang awal</dt>
					<dd class="tabular-nums">{formatRupiah(shift.opening_cash)}</dd>
				</div>
				{#each shift.sums as s (s.source + s.method)}
					<div class="flex justify-between gap-3">
						<dt>{t(`cash.source.${s.source}`)}, {t(`payment.method.${s.method}`)} ({s.count})</dt>
						<dd class="tabular-nums">{formatRupiah(s.amount)}</dd>
					</div>
				{/each}
				<div class="flex justify-between gap-3 border-t pt-1 font-semibold">
					<dt>Tunai yang seharusnya ada</dt>
					<dd class="tabular-nums">{formatRupiah(shift.expected_cash)}</dd>
				</div>
			</dl>
		{/if}
		<Field label={shift ? 'Tunai yang dihitung (Rp)' : 'Uang awal di laci (Rp)'} id="shift-cash">
			<Input id="shift-cash" bind:value={cash} inputmode="decimal" required />
		</Field>
		{#if shift}
			{#if difference}
				<p class="text-sm text-destructive">
					{difference > 0 ? 'Lebih' : 'Kurang'}
					{formatRupiah(Math.abs(difference).toFixed(2))} dari yang seharusnya.
				</p>
			{/if}
			<Field label="Catatan (opsional)" id="shift-note">
				<Input id="shift-note" bind:value={note} />
			</Field>
		{/if}
		<FormActions
			label={shift ? 'Tutup shift' : 'Buka shift'}
			loading={busy}
			oncancel={() => (open = false)}
		/>
	</form>
</Dialog>
