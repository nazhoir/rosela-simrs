<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The electronic prescription of a visit. An outpatient's goes to the
     pharmacy when the examination ends, an inpatient's when it is sent. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatDateTime, t } from '@rosela/i18n';
	import { Badge, Button, Card, Dialog, Field, Input, Select, Table } from '@rosela/ui';
	import { untrack } from 'svelte';
	import { api } from '#lib/api.js';
	import CodeSearch from '#lib/components/code-search.svelte';
	import FormActions from '#lib/components/form-actions.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import { rxLines } from '#lib/prescription.js';
	import { session } from '#lib/session.svelte.js';
	import CompoundDialog, { type CompoundDraft } from './compound-dialog.svelte';

	type Item = {
		drug_id: string;
		drug_name: string;
		dose: string;
		frequency: string;
		route: Schemas['Route'];
		quantity: string;
		instructions: string;
	};

	const routes = [
		'oral',
		'topical',
		'inhalation',
		'ophthalmic',
		'otic',
		'nasal',
		'rectal',
		'vaginal',
		'injection',
		'other'
	] as const;
	const purposes = ['treatment', 'ward_stock', 'discharge'] as const;

	let {
		rec,
		visitOpen,
		onchange
	}: {
		rec: Schemas['ClinicalRecord'];
		/** The visit has not ended. */
		visitOpen: boolean;
		onchange: () => void;
	} = $props();

	const facility_id = session.facilityId!;
	const visit_id = $derived(rec.visit.id);
	let failure = $state<string | null>(null);
	let busy = $state(false);
	let items = $state<Item[]>([]);
	let compounds = $state<CompoundDraft[]>([]);
	let purpose = $state<Schemas['PrescriptionPurpose']>('treatment');
	let rxNote = $state('');
	let rxDirty = $state(false);
	let open = $state(false);
	/** The medicine edited in the dialog and its place in the list; null adds one. */
	let drug = $state<Item | null>(null);
	let drugAt = $state<number | null>(null);
	/** The compounded drug edited: its place in the list, or 'new'. */
	let mixing = $state<number | 'new' | null>(null);
	let methods = $state<Schemas['CompoundingMethod'][]>([]);

	$effect(() => {
		if (editable && session.can('pharmacy.drug.read'))
			void api
				.GET('/api/v1/facilities/{facility_id}/pharmacy/pricing', {
					params: { path: { facility_id } }
				})
				.then(({ data }) => (methods = data?.methods ?? []));
	});

	// An inpatient writes one prescription after another; the latest one,
	// once sent, joins the earlier ones and the form starts empty.
	const rxSent = $derived(
		rec.prescription && rec.prescription.status !== 'draft' ? rec.prescription : null
	);
	const editable = $derived(
		visitOpen && (!rxSent || !!rec.inpatient) && session.can('emr.prescription.write')
	);
	const earlierRx = $derived(
		rec.inpatient && rxSent
			? [rxSent, ...(rec.earlier_prescriptions ?? [])]
			: (rec.earlier_prescriptions ?? [])
	);

	// A freshly loaded record replaces the list, unless it was edited here.
	$effect(() => {
		const data = rec;
		if (untrack(() => rxDirty)) return;
		const current =
			data.inpatient && data.prescription?.status !== 'draft' ? null : data.prescription;
		const lines = current ? rxLines(current) : [];
		items = lines
			.filter((l) => !l.compound)
			.map((l) => ({
				drug_id: l.items[0]!.drug_id,
				drug_name: l.name,
				dose: l.dose,
				frequency: l.frequency,
				route: l.route,
				quantity: l.items[0]!.quantity,
				instructions: l.instructions ?? ''
			}));
		compounds = lines.flatMap((l) =>
			l.compound
				? [
						{
							...l.compound,
							instructions: l.instructions ?? '',
							items: l.items.map((i) => ({
								drug_id: i.drug_id,
								drug_name: i.drug_name,
								per_unit: i.per_unit ?? '',
								quantity: i.quantity
							}))
						}
					]
				: []
		);
		purpose = current?.purpose ?? 'treatment';
		rxNote = current?.note ?? '';
	});

	function close() {
		open = false;
		failure = null;
	}

	/** Saves the draft when it changed; returns what went wrong, if anything. */
	export async function save(
		next: Item[] = items,
		mixed: CompoundDraft[] = compounds
	): Promise<string | null> {
		if (!rxDirty && next === items && mixed === compounds) return null;
		const { error } = await api.PUT(
			'/api/v1/facilities/{facility_id}/visits/{visit_id}/prescription',
			{
				params: { path: { facility_id, visit_id } },
				body: {
					note: rxNote || undefined,
					purpose,
					compounds: mixed.map((c) => ({
						name: c.name,
						method: c.method,
						quantity: c.quantity,
						unit: c.unit,
						dose: c.dose,
						frequency: c.frequency,
						route: c.route,
						instructions: c.instructions || undefined,
						items: c.items.map((i) => ({
							drug_id: i.drug_id,
							per_unit: i.per_unit,
							quantity: i.quantity
						}))
					})),
					items: next.map((i) => ({
						drug_id: i.drug_id,
						dose: i.dose,
						frequency: i.frequency,
						route: i.route,
						quantity: i.quantity,
						instructions: i.instructions || undefined
					}))
				}
			}
		);
		if (error) return errorText(error);
		items = next;
		compounds = mixed;
		rxDirty = false;
		return null;
	}

	// Inpatient: the draft goes to the pharmacy now.
	async function submitPrescription() {
		failure = null;
		busy = true;
		failure = await save();
		if (failure) {
			busy = false;
			return;
		}
		const { error } = await api.POST(
			'/api/v1/facilities/{facility_id}/visits/{visit_id}/prescription/submit',
			{ params: { path: { facility_id, visit_id } } }
		);
		busy = false;
		if (error) {
			failure = errorText(error);
			return;
		}
		items = [];
		compounds = [];
		purpose = 'treatment';
		rxNote = '';
		onchange();
	}

	async function searchDrugs(q: string) {
		const { data } = await api.GET('/api/v1/facilities/{facility_id}/drugs', {
			params: { path: { facility_id }, query: { q, payer: rec.visit.payer } }
		});
		return data?.items ?? [];
	}

	function openDrug(at: number | null) {
		failure = null;
		drugAt = at;
		drug = at === null ? null : { ...items[at]! };
		open = true;
	}

	function pickDrug(d: Schemas['Drug']) {
		drug = {
			drug_id: d.id,
			drug_name: d.strength ? `${d.name} ${d.strength}` : d.name,
			dose: `1 ${d.unit}`,
			frequency: '',
			route: 'oral',
			quantity: '',
			instructions: ''
		};
	}

	async function saveDrug(e: SubmitEvent) {
		e.preventDefault();
		if (!drug) return;
		failure = null;
		busy = true;
		const edited = { ...drug, quantity: drug.quantity.trim().replace(',', '.') };
		const next =
			drugAt === null ? [...items, edited] : items.map((i, n) => (n === drugAt ? edited : i));
		failure = await save(next);
		if (!failure) close();
		busy = false;
	}

	async function removeDrug(at: number) {
		failure = await save(items.filter((_, n) => n !== at));
	}

	async function saveCompound(compound: CompoundDraft) {
		busy = true;
		failure = await save(
			items,
			mixing === 'new'
				? [...compounds, compound]
				: compounds.map((c, n) => (n === mixing ? compound : c))
		);
		if (!failure) mixing = null;
		busy = false;
	}
	async function removeCompound(at: number) {
		failure = await save(
			items,
			compounds.filter((_, n) => n !== at)
		);
	}
</script>

<FormError message={open || mixing !== null ? null : failure} />
<Card contentClass="grid gap-3">
	<div class="flex flex-wrap items-center justify-between gap-2">
		<h2 class="text-lg font-bold">
			{rec.inpatient ? 'Resep elektronik rawat inap' : 'Resep elektronik ke Farmasi rawat jalan'}
		</h2>
		{#if rec.prescription && !(rec.inpatient && rxSent)}
			<Badge>{t(`prescription.status.${rec.prescription.status}`)}</Badge>
		{/if}
	</div>
	<div class="overflow-x-auto">
		<Table.Root class="w-full text-left text-sm">
			<Table.Header class="border-b text-muted-foreground">
				<Table.Row>
					<Table.Head class="px-2 py-2 font-medium">Obat</Table.Head>
					<Table.Head class="px-2 py-2 font-medium">Dosis</Table.Head>
					<Table.Head class="px-2 py-2 font-medium">Aturan pakai</Table.Head>
					<Table.Head class="px-2 py-2 font-medium">Rute</Table.Head>
					<Table.Head class="px-2 py-2 font-medium">Jumlah</Table.Head>
					<Table.Head class="px-2 py-2"></Table.Head>
				</Table.Row>
			</Table.Header>
			<Table.Body class="divide-y">
				{#each items as i, n (n)}
					<Table.Row>
						<Table.Cell class="px-2 py-2 font-medium">{i.drug_name}</Table.Cell>
						<Table.Cell class="px-2 py-2">{i.dose}</Table.Cell>
						<Table.Cell class="px-2 py-2">
							{i.frequency}
							{#if i.instructions}
								<span class="block text-xs text-muted-foreground">{i.instructions}</span>
							{/if}
						</Table.Cell>
						<Table.Cell class="px-2 py-2">{t(`route.${i.route}`)}</Table.Cell>
						<Table.Cell class="px-2 py-2 tabular-nums">{Number(i.quantity)}</Table.Cell>
						<Table.Cell class="px-2 py-2 text-right whitespace-nowrap">
							{#if editable}
								<Button size="sm" variant="ghost" onclick={() => openDrug(n)}>Ubah</Button>
								<Button size="sm" variant="ghost" onclick={() => removeDrug(n)}>Hapus</Button>
							{/if}
						</Table.Cell>
					</Table.Row>
				{/each}
				{#each compounds as c, n (n)}
					<Table.Row>
						<Table.Cell class="px-2 py-2">
							<span class="font-medium">{c.name}</span>
							<Badge>{c.method}</Badge>
							<span class="block text-xs text-muted-foreground">
								{c.items.map((i) => `${i.drug_name} ${i.per_unit}`).join(', ')}
							</span>
						</Table.Cell>
						<Table.Cell class="px-2 py-2">{c.dose}</Table.Cell>
						<Table.Cell class="px-2 py-2">
							{c.frequency}
							{#if c.instructions}
								<span class="block text-xs text-muted-foreground">{c.instructions}</span>
							{/if}
						</Table.Cell>
						<Table.Cell class="px-2 py-2">{t(`route.${c.route}`)}</Table.Cell>
						<Table.Cell class="px-2 py-2 tabular-nums">{Number(c.quantity)} {c.unit}</Table.Cell>
						<Table.Cell class="px-2 py-2 text-right whitespace-nowrap">
							{#if editable}
								<Button
									size="sm"
									variant="ghost"
									onclick={() => {
										failure = null;
										mixing = n;
									}}
								>
									Ubah
								</Button>
								<Button size="sm" variant="ghost" onclick={() => removeCompound(n)}>Hapus</Button>
							{/if}
						</Table.Cell>
					</Table.Row>
				{/each}
				{#if items.length + compounds.length === 0}
					<Table.Row>
						<Table.Cell colspan={6} class="px-2 py-4 text-center text-muted-foreground">
							Belum ada obat.
						</Table.Cell>
					</Table.Row>
				{/if}
			</Table.Body>
		</Table.Root>
	</div>
	{#if editable}
		<div class="grid gap-3 sm:grid-cols-2 sm:items-end">
			<div class="flex flex-wrap gap-2">
				<Button size="sm" variant="outline" onclick={() => openDrug(null)}>Tambah obat</Button>
				<Button
					size="sm"
					variant="outline"
					onclick={() => {
						failure = null;
						mixing = 'new';
					}}
				>
					Tambah racikan
				</Button>
			</div>
			{#if rec.inpatient}
				<Field label="Tujuan resep" id="rx_purpose">
					<Select id="rx_purpose" bind:value={purpose} onchange={() => (rxDirty = true)}>
						{#each purposes as p (p)}
							<option value={p}>{t(`prescription.purpose.${p}`)}</option>
						{/each}
					</Select>
				</Field>
			{/if}
			<Field label="Catatan resep" id="rx_note">
				<Input id="rx_note" bind:value={rxNote} oninput={() => (rxDirty = true)} />
			</Field>
		</div>
		{#if rec.inpatient}
			<div class="flex flex-wrap items-center gap-3">
				<Button
					loading={busy}
					disabled={items.length + compounds.length === 0}
					onclick={submitPrescription}
				>
					Kirim resep ke farmasi
				</Button>
				<span class="text-sm text-muted-foreground">
					Resep berikutnya ditulis sebagai resep baru.
				</span>
			</div>
		{/if}
	{/if}
	{#if earlierRx.length > 0}
		<div class="grid gap-2 border-t pt-3">
			<h3 class="text-sm font-semibold">Resep sebelumnya</h3>
			<ul class="grid gap-2 text-sm">
				{#each earlierRx as r (r.id)}
					<li class="rounded-md border p-2">
						<span class="flex flex-wrap items-center justify-between gap-2">
							<span class="text-muted-foreground">
								{r.submitted_at ? formatDateTime(r.submitted_at) : formatDateTime(r.created_at)}
							</span>
							<Badge>{t(`prescription.status.${r.status}`)}</Badge>
						</span>
						<span class="block">
							{#if r.purpose !== 'treatment'}{t(`prescription.purpose.${r.purpose}`)}:{/if}
							{rxLines(r)
								.map((l) => `${l.name} ${l.dose} ${l.frequency}`)
								.join('; ')}
						</span>
					</li>
				{/each}
			</ul>
		</div>
	{/if}
</Card>

<Dialog
	{open}
	title={drugAt === null ? 'Tambah obat' : 'Ubah obat'}
	error={failure}
	onclose={close}
>
	<form class="grid gap-4" onsubmit={saveDrug}>
		{#if drug}
			<p class="flex flex-wrap items-center justify-between gap-2 rounded-lg border px-3 py-2">
				<span class="font-semibold">{drug.drug_name}</span>
				{#if drugAt === null}
					<Button size="sm" variant="ghost" onclick={() => (drug = null)}>Ganti</Button>
				{/if}
			</p>
			<div class="grid gap-4 sm:grid-cols-2">
				<Field label="Dosis" id="rx_dose"><Input id="rx_dose" bind:value={drug.dose} /></Field>
				<Field label="Aturan pakai" id="rx_frequency">
					<Input id="rx_frequency" bind:value={drug.frequency} placeholder="3 x 1, sesudah makan" />
				</Field>
				<Field label="Rute" id="rx_route">
					<Select id="rx_route" bind:value={drug.route}>
						{#each routes as r (r)}
							<option value={r}>{t(`route.${r}`)}</option>
						{/each}
					</Select>
				</Field>
				<Field label="Jumlah" id="rx_quantity">
					<Input id="rx_quantity" bind:value={drug.quantity} inputmode="decimal" />
				</Field>
			</div>
			<Field label="Petunjuk tambahan (opsional)" id="rx_instructions">
				<Input
					id="rx_instructions"
					bind:value={drug.instructions}
					placeholder="Habiskan, hentikan bila timbul ruam"
				/>
			</Field>
		{:else}
			<CodeSearch
				inline
				id="drug"
				label="Cari obat"
				search={searchDrugs}
				pick={pickDrug}
				key={(d) => d.id}
			>
				{#snippet item(d)}{d.name}
					{d.strength ?? ''}
					<span class="text-muted-foreground">· {t(`drug.form.${d.form}`)}</span>{/snippet}
			</CodeSearch>
		{/if}
		<FormActions
			label="Simpan obat"
			loading={busy}
			disabled={!drug || !drug.dose.trim() || !drug.frequency.trim() || !drug.quantity.trim()}
			oncancel={close}
		/>
	</form>
</Dialog>

<CompoundDialog
	open={mixing !== null}
	initial={typeof mixing === 'number' ? (compounds[mixing] ?? null) : null}
	{methods}
	{routes}
	search={searchDrugs}
	error={failure}
	{busy}
	onclose={() => {
		mixing = null;
		failure = null;
	}}
	onsave={saveCompound}
/>
