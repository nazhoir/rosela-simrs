<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Makes one document of the supplies, on its own or following another
     (`source`), whose open lines are then filled in. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatRupiah, t } from '@rosela/i18n';
	import { Button, Card, Checkbox, Field, Input, Select, Table } from '@rosela/ui';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { api } from '#lib/api.js';
	import FormError from '#lib/components/form-error.svelte';
	import { given } from '#lib/forms.js';
	import { session } from '#lib/session.svelte.js';
	import {
		hasCost,
		hasSupplier,
		needsUnit,
		remaining,
		type Domain,
		type Kind
	} from '#lib/supplies.js';

	const facility_id = session.facilityId!;
	const query = page.url.searchParams;
	const domain = (query.get('domain') ?? 'general') as Domain;
	const kind = (query.get('kind') ?? 'request') as Kind;
	const source_id = query.get('source') ?? undefined;

	type Good = { id: string; code: string; name: string; unit: string; stock?: string };
	let goods = $state<Good[]>([]);
	let units = $state<Schemas['Unit'][]>([]);
	let suppliers = $state<Schemas['Supplier'][]>([]);
	let source = $state<Schemas['SupplyDocument'] | null>(null);
	let unit_id = $state('');
	let supplier_id = $state('');
	let reference_no = $state('');
	let urgent = $state(false);
	let note = $state('');
	let lines = $state([{ item_id: '', quantity: '', unit_cost: '' }]);
	let failure = $state<string | null>(null);
	let busy = $state(false);

	async function load() {
		const path = { facility_id };
		if (domain === 'pharmacy') {
			const { data } = await api.GET('/api/v1/facilities/{facility_id}/drugs', {
				params: { path }
			});
			goods = (data?.items ?? []).filter((d) => d.is_active);
		} else {
			const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/supplies/items', {
				params: { path, query: { domain } }
			});
			goods = (data?.items ?? [])
				.filter((i) => i.is_active)
				.map((i) => ({ ...i, stock: i.quantity }));
			failure = data ? null : errorText(error);
		}
		if (session.can('core.unit.read')) {
			const { data } = await api.GET('/api/v1/facilities/{facility_id}/units', {
				params: { path }
			});
			units = (data?.items ?? []).filter((u) => u.is_active);
		}
		if (hasSupplier(kind)) {
			const { data } = await api.GET('/api/v1/facilities/{facility_id}/pharmacy/suppliers', {
				params: { path }
			});
			suppliers = (data?.items ?? []).filter((s) => s.is_active);
		}
		if (source_id) {
			const { data, error } = await api.GET(
				'/api/v1/facilities/{facility_id}/supplies/documents/{document_id}',
				{ params: { path: { facility_id, document_id: source_id } } }
			);
			if (!data) {
				failure = errorText(error);
				return;
			}
			source = data;
			unit_id = data.unit_id ?? '';
			supplier_id = data.supplier_id ?? '';
			lines = data.lines
				.filter((l) => remaining(l) > 0)
				.map((l) => ({
					item_id: l.item_id,
					quantity: String(remaining(l)),
					unit_cost: Number(l.unit_cost) ? l.unit_cost : ''
				}));
		}
	}
	$effect(() => {
		void load();
	});

	const total = $derived(
		lines.reduce((sum, l) => sum + (Number(l.quantity) || 0) * (Number(l.unit_cost) || 0), 0)
	);
	const goodOf = (id: string) => goods.find((g) => g.id === id);

	async function save(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const { data, error } = await api.POST('/api/v1/facilities/{facility_id}/supplies/documents', {
			params: { path: { facility_id } },
			body: {
				domain,
				kind,
				unit_id: unit_id || undefined,
				supplier_id: hasSupplier(kind) ? supplier_id || undefined : undefined,
				source_id,
				reference_no: given(reference_no),
				urgent,
				note: given(note),
				lines: lines.map((l) => ({
					item_id: l.item_id,
					quantity: String(l.quantity || 0),
					unit_cost: hasCost(kind) ? String(l.unit_cost || 0) : undefined
				}))
			}
		});
		busy = false;
		if (data) goto(resolve('/(app)/supplies/[documentId]', { documentId: data.id }));
		else failure = errorText(error);
	}
</script>

<div>
	<h1 class="text-2xl font-extrabold">{t(`supply.kind.${kind}`)}</h1>
	<p class="text-sm text-muted-foreground">
		{t(`supply.domain.${domain}`)}{source ? ` · dari ${source.number}` : ''}
	</p>
</div>
<FormError message={failure} />

<form class="grid gap-4" onsubmit={save}>
	<Card contentClass="flex flex-wrap items-end gap-3">
		{#if needsUnit(kind) || kind === 'proposal'}
			<Field label={needsUnit(kind) ? 'Unit' : 'Unit (opsional)'} id="unit">
				<Select id="unit" bind:value={unit_id} required={needsUnit(kind)}>
					<option value="">Pilih unit</option>
					{#each units as u (u.id)}<option value={u.id}>{u.name}</option>{/each}
				</Select>
			</Field>
		{/if}
		{#if hasSupplier(kind)}
			<Field label="Pemasok" id="supplier">
				<Select id="supplier" bind:value={supplier_id} required>
					<option value="">Pilih pemasok</option>
					{#each suppliers as s (s.id)}<option value={s.id}>{s.name}</option>{/each}
				</Select>
			</Field>
		{/if}
		{#if kind === 'receipt' || kind === 'grant' || kind === 'supplier_return'}
			<Field label={kind === 'grant' ? 'Nomor surat hibah' : 'Nomor faktur'} id="reference">
				<Input id="reference" bind:value={reference_no} />
			</Field>
		{/if}
		<Field label="Catatan (opsional)" id="note"><Input id="note" bind:value={note} /></Field>
		{#if kind === 'request' || kind === 'proposal'}
			<label class="flex items-center gap-2 pb-2 text-sm">
				<Checkbox bind:checked={urgent} />
				Segera
			</label>
		{/if}
	</Card>
	<Card title="Barang">
		<div class="overflow-x-auto">
			<Table.Root>
				<Table.Header>
					<Table.Row class="hover:bg-transparent">
						<Table.Head>Barang</Table.Head>
						<Table.Head>{kind === 'count' ? 'Ditemukan' : 'Jumlah'}</Table.Head>
						{#if hasCost(kind)}<Table.Head>Harga satuan (Rp)</Table.Head>{/if}
						<Table.Head></Table.Head>
					</Table.Row>
				</Table.Header>
				<Table.Body>
					{#each lines as l, n (n)}
						<Table.Row>
							<Table.Cell class="min-w-56">
								<Select aria-label="Barang {n + 1}" bind:value={l.item_id} required>
									<option value="">Pilih barang</option>
									{#each goods as g (g.id)}<option value={g.id}>{g.name} ({g.code})</option>{/each}
								</Select>
								{#if goodOf(l.item_id)?.stock !== undefined}
									<span class="text-xs text-muted-foreground">
										Stok {Number(goodOf(l.item_id)!.stock).toLocaleString('id-ID')}
										{goodOf(l.item_id)!.unit}
									</span>
								{/if}
							</Table.Cell>
							<Table.Cell class="w-32">
								<Input
									aria-label="Jumlah {n + 1}"
									type="number"
									min="0"
									step="0.01"
									bind:value={l.quantity}
									required
								/>
							</Table.Cell>
							{#if hasCost(kind)}
								<Table.Cell class="w-40">
									<Input
										aria-label="Harga satuan {n + 1}"
										type="number"
										min="0"
										step="0.01"
										bind:value={l.unit_cost}
									/>
								</Table.Cell>
							{/if}
							<Table.Cell>
								<Button
									size="sm"
									variant="ghost"
									disabled={lines.length === 1}
									onclick={() => (lines = lines.filter((_, i) => i !== n))}
								>
									Hapus
								</Button>
							</Table.Cell>
						</Table.Row>
					{/each}
				</Table.Body>
			</Table.Root>
		</div>
		<div class="mt-3 flex flex-wrap items-center justify-between gap-3">
			<Button
				size="sm"
				variant="outline"
				onclick={() => (lines = [...lines, { item_id: '', quantity: '', unit_cost: '' }])}
			>
				Tambah baris
			</Button>
			{#if hasCost(kind)}<p class="font-semibold">Total {formatRupiah(String(total))}</p>{/if}
		</div>
	</Card>
	<div class="flex gap-2">
		<Button type="submit" loading={busy}>Simpan</Button>
		<Button variant="ghost" href={resolve('/(app)/supplies')}>{t('action.cancel')}</Button>
	</div>
</form>
