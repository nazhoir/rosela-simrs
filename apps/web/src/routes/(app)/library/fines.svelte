<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- What members owe the library. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatRupiah, t } from '@rosela/i18n';
	import {
		Badge,
		Button,
		Card,
		Checkbox,
		DataTable,
		Dialog,
		Field,
		Input,
		Select,
		Table
	} from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import ReasonDialog from '#lib/components/reason-dialog.svelte';
	import { formatDate, monthStart, today } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';

	type Row = Schemas['LibraryFine'];
	const facility_id = session.facilityId!;
	let due = $state(true);
	let from = $state(monthStart());
	let to = $state(today());
	let rows = $state<Row[]>([]);
	let failure = $state<string | null>(null);
	let paying = $state<Row | null>(null);
	let waiving = $state<Row | null>(null);
	let method = $state<Schemas['MoneyMethod']>('cash');
	let reference = $state('');
	let dialogFailure = $state<string | null>(null);
	let busy = $state(false);

	async function load() {
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/library/fines', {
			params: { path: { facility_id }, query: due ? { due } : { from, to } }
		});
		failure = error ? errorText(error) : null;
		if (data) rows = data.items;
	}
	$effect(() => void load());

	async function pay(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const { error } = await api.POST(
			'/api/v1/facilities/{facility_id}/library/fines/{fine_id}/pay',
			{
				params: { path: { facility_id, fine_id: paying!.id } },
				body: { method, reference: method === 'cash' ? undefined : reference }
			}
		);
		busy = false;
		dialogFailure = error ? errorText(error) : null;
		if (error) return;
		paying = null;
		await load();
	}

	async function waive(reason: string) {
		const { error } = await api.POST(
			'/api/v1/facilities/{facility_id}/library/fines/{fine_id}/waive',
			{ params: { path: { facility_id, fine_id: waiving!.id } }, body: { reason } }
		);
		if (error) return errorText(error);
		await load();
		return null;
	}
</script>

<FormError message={failure} />
<Card>
	<div class="mb-3 flex flex-wrap items-end gap-3">
		<label class="flex items-center gap-2 pb-2 text-sm">
			<Checkbox bind:checked={due} /> Belum dibayar
		</label>
		<Field label="Dari" id="fine-from">
			<Input id="fine-from" type="date" bind:value={from} disabled={due} />
		</Field>
		<Field label="Sampai" id="fine-to">
			<Input id="fine-to" type="date" bind:value={to} disabled={due} />
		</Field>
	</div>
	<DataTable
		columns={['Nomor', 'Anggota', 'Judul', 'Sebab', 'Jumlah', 'Pembayaran']}
		{rows}
		empty="Tidak ada denda."
	>
		{#snippet row(f)}
			<Table.Cell class="px-3 py-2">
				<span class="font-mono text-xs">{f.number}</span>
				<span class="block text-xs text-muted-foreground">{formatDate(f.created_on)}</span>
			</Table.Cell>
			<Table.Cell class="px-3 py-2">{f.member_name}</Table.Cell>
			<Table.Cell class="px-3 py-2">{f.title_name}</Table.Cell>
			<Table.Cell class="px-3 py-2">{t(`library.fine.${f.reason}`)}</Table.Cell>
			<Table.Cell class="px-3 py-2 tabular-nums">{formatRupiah(f.amount)}</Table.Cell>
			<Table.Cell class="px-3 py-2">
				{#if f.method}
					{t(`payment.method.${f.method}`)}
					<span class="block text-xs text-muted-foreground">{f.paid_by_name}</span>
				{:else if f.waived_at}
					<Badge>Dibebaskan</Badge>
					<span class="block text-xs text-muted-foreground">{f.waive_reason}</span>
				{:else}
					<Button
						size="sm"
						variant="outline"
						onclick={() => {
							paying = f;
							dialogFailure = null;
						}}
					>
						Terima pembayaran
					</Button>
					<Button size="sm" variant="ghost" onclick={() => (waiving = f)}>Bebaskan</Button>
				{/if}
			</Table.Cell>
		{/snippet}
	</DataTable>
</Card>

<Dialog
	open={paying !== null}
	title="Bayar denda {paying?.number ?? ''}"
	description={paying ? `${paying.member_name}, ${formatRupiah(paying.amount)}` : undefined}
	error={dialogFailure}
	onclose={() => (paying = null)}
>
	<form class="grid gap-4" onsubmit={pay}>
		<Field label="Pembayaran" id="fine-method">
			<Select id="fine-method" bind:value={method}>
				{#each ['cash', 'edc', 'transfer'] as const as m (m)}
					<option value={m}>{t(`payment.method.${m}`)}</option>
				{/each}
			</Select>
		</Field>
		{#if method !== 'cash'}
			<Field label="Referensi" id="fine-reference">
				<Input id="fine-reference" bind:value={reference} required autocomplete="off" />
			</Field>
		{/if}
		<FormActions label="Terima pembayaran" loading={busy} oncancel={() => (paying = null)} />
	</form>
</Dialog>

{#if waiving}
	<ReasonDialog
		title="Bebaskan denda"
		description={`${waiving.number}, ${waiving.member_name}. Alasannya tersimpan pada denda.`}
		label="Bebaskan denda"
		act={waive}
		onclose={() => (waiving = null)}
	/>
{/if}
