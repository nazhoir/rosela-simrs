<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Enters or corrects the results of an order. Only what changed is sent:
     every value sent is kept as a new entry. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText } from '@rosela/i18n';
	import { Dialog, Field, Input } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import { session } from '#lib/session.svelte.js';

	type Order = Schemas['LabOrder'];
	let { onsaved }: { onsaved: (order: Order) => void } = $props();

	const facility_id = session.facilityId!;
	let open = $state(false);
	let failure = $state<string | null>(null);
	let busy = $state(false);
	let current = $state<Order | null>(null);
	let values = $state<Record<string, { value: string; abnormal: boolean; note: string }>>({});
	let correctionReason = $state('');

	const valueOf = (item: Order['items'][number]) =>
		item.result?.value_numeric ?? item.result?.value_text ?? '';

	export function start(order: Order) {
		current = order;
		correctionReason = '';
		values = Object.fromEntries(
			order.items.map((i) => [
				i.id,
				{
					value: valueOf(i),
					abnormal: i.result?.flag === 'abnormal',
					note: i.result?.note ?? ''
				}
			])
		);
		failure = null;
		open = true;
	}

	function close() {
		open = false;
		failure = null;
	}

	async function saveResults(e: SubmitEvent) {
		e.preventDefault();
		const o = current!;
		const items = o.items
			.filter((i) => {
				const v = values[i.id];
				if (!v || v.value.trim() === '') return false;
				return (
					!i.result ||
					v.value !== valueOf(i) ||
					v.abnormal !== (i.result.flag === 'abnormal') ||
					v.note !== (i.result.note ?? '')
				);
			})
			.map((i) => ({
				order_item_id: i.id,
				value: values[i.id]!.value,
				abnormal: values[i.id]!.abnormal,
				note: values[i.id]!.note || undefined
			}));
		if (items.length === 0) {
			failure = 'Belum ada hasil yang diisi atau diubah.';
			return;
		}
		busy = true;
		const { data, error } = await api.PUT(
			'/api/v1/facilities/{facility_id}/lab/orders/{order_id}/results',
			{
				params: { path: { facility_id, order_id: o.entry.id } },
				body: { items, correction_reason: correctionReason || undefined }
			}
		);
		busy = false;
		if (data) {
			close();
			onsaved(data);
		} else failure = errorText(error);
	}
</script>

<Dialog
	{open}
	title="Hasil pemeriksaan"
	description={current ? `${current.entry.patient_name} · ${current.entry.number}` : undefined}
	size="lg"
	error={failure}
	onclose={close}
>
	{#if current}
		<form class="grid gap-4" onsubmit={saveResults} novalidate>
			<ul class="grid gap-3">
				{#each current.items as i (i.id)}
					{#if values[i.id]}
						<li
							class="grid gap-3 rounded-lg border p-3 sm:grid-cols-[1fr_12rem_1fr] sm:items-start"
						>
							<div class="text-sm">
								<p class="font-medium">{i.test_name}</p>
								<p class="text-xs text-muted-foreground">
									{i.section}{i.reference ? ` · rujukan ${i.reference}` : ''}
								</p>
							</div>
							<div class="grid gap-1.5">
								<div class="flex items-center gap-2">
									<Input
										bind:value={values[i.id]!.value}
										inputmode={i.value_type === 'numeric' ? 'decimal' : 'text'}
										aria-label="Hasil {i.test_name}"
									/>
									{#if i.unit}<span class="text-sm text-muted-foreground">{i.unit}</span>{/if}
								</div>
								{#if i.value_type === 'text'}
									<label class="flex items-center gap-1.5 text-xs">
										<input type="checkbox" bind:checked={values[i.id]!.abnormal} /> Di luar rujukan
									</label>
								{/if}
							</div>
							<Input
								bind:value={values[i.id]!.note}
								placeholder="Catatan (opsional)"
								aria-label="Catatan {i.test_name}"
							/>
						</li>
					{/if}
				{/each}
			</ul>
			{#if current.entry.status === 'validated'}
				<Field label="Alasan koreksi" id="correction">
					<Input
						id="correction"
						bind:value={correctionReason}
						placeholder="Wajib untuk hasil yang sudah dirilis"
					/>
				</Field>
			{/if}
			<FormActions label="Simpan hasil" loading={busy} oncancel={close} />
		</form>
	{/if}
</Dialog>
