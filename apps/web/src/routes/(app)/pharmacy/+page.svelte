<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Outpatient pharmacy: prescriptions that arrive from the polyclinics
     (live), the pharmacist's review (telaah resep), drug labels and the
     handover with drug information. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatDateTime, formatRupiah, t } from '@rosela/i18n';
	import {
		Badge,
		Button,
		Card,
		Checkbox,
		Dialog,
		Empty,
		Field,
		Input,
		Select,
		Table,
		Textarea
	} from '@rosela/ui';
	import { resolve } from '$app/paths';
	import { api } from '#lib/api.js';
	import DrugClaim from '#lib/components/drug-claim.svelte';
	import FormActions from '#lib/components/form-actions.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import StatusFilter from '#lib/components/status-filter.svelte';
	import { connectEvents } from '#lib/events.js';
	import { formatDate, formatDay, formatTime, sexShort } from '#lib/format.js';
	import { rxLines } from '#lib/prescription.js';
	import { session } from '#lib/session.svelte.js';

	type Status = 'submitted' | 'reviewed' | 'dispensed';
	const facility_id = session.facilityId!;
	const canDispense = session.can('pharmacy.prescription.dispense');

	let entries = $state<Schemas['PharmacyEntry'][]>([]);
	let filter = $state<Status | 'all'>('all');
	let selectedId = $state<string | null>(null);
	let rx = $state<Schemas['PharmacyPrescription'] | null>(null);
	let failure = $state<string | null>(null);
	let busy = $state(false);
	let dialog = $state<'review' | 'dispense' | null>(null);
	function openDialog(which: 'review' | 'dispense') {
		failure = null;
		if (rx) show(rx);
		dialog = which;
	}
	let checks = $state({ administrative: false, pharmaceutical: false, clinical: false, note: '' });
	let given = $state<Record<string, { quantity: string; short_reason: string }>>({});
	let handover = $state({
		received_by: '',
		receiver_relation: 'patient' as Schemas['ReceiverRelation'],
		counselled: false,
		note: ''
	});

	const counts = $derived({
		all: entries.length,
		submitted: entries.filter((e) => e.status === 'submitted').length,
		reviewed: entries.filter((e) => e.status === 'reviewed').length,
		dispensed: entries.filter((e) => e.status === 'dispensed').length
	});
	const shown = $derived(filter === 'all' ? entries : entries.filter((e) => e.status === filter));
	const total = $derived(
		rx
			? rx.prescription.items.reduce((sum, i) => {
					const price = Number(rx!.prices.find((p) => p.drug_id === i.drug_id)?.price ?? 0);
					const q = Number((given[i.id]?.quantity ?? i.quantity).replace(',', '.')) || 0;
					return sum + price * q;
				}, 0)
			: 0
	);
	const lines = $derived(rx ? rxLines(rx.prescription) : []);
	const dispensedTotal = $derived(
		rx?.dispense?.items.reduce(
			(s, i) => s + Number(i.unit_price) * Number(i.quantity),
			Number(rx.dispense.service_fee)
		) ?? 0
	);

	async function loadList() {
		const { data, error } = await api.GET(
			'/api/v1/facilities/{facility_id}/pharmacy/prescriptions',
			{
				params: { path: { facility_id } }
			}
		);
		if (data) entries = data.items;
		else failure = errorText(error);
	}

	async function open(id: string) {
		selectedId = id;
		failure = null;
		const { data, error } = await api.GET(
			'/api/v1/facilities/{facility_id}/pharmacy/prescriptions/{prescription_id}',
			{ params: { path: { facility_id, prescription_id: id } } }
		);
		if (!data) {
			failure = errorText(error);
			return;
		}
		show(data);
	}

	function show(data: Schemas['PharmacyPrescription']) {
		rx = data;
		checks = { administrative: false, pharmaceutical: false, clinical: false, note: '' };
		given = Object.fromEntries(
			data.prescription.items.map((i) => [
				i.id,
				{ quantity: Number(i.quantity).toString(), short_reason: '' }
			])
		);
		handover = {
			received_by: data.patient.full_name,
			receiver_relation: 'patient',
			counselled: false,
			note: ''
		};
	}

	$effect(() => {
		void loadList();
		return connectEvents(
			{
				onEvent: (e) => {
					if (e.name !== 'pharmacy.changed') return;
					void loadList();
					const data = e.data as { prescription_id?: string };
					if (data.prescription_id && data.prescription_id === selectedId && !busy && !dialog)
						void open(data.prescription_id);
				},
				onReconnect: () => void loadList()
			},
			`/api/v1/facilities/${facility_id}/pharmacy/events`
		);
	});

	async function review(e: SubmitEvent) {
		e.preventDefault();
		if (!rx) return;
		failure = null;
		busy = true;
		const { data, error } = await api.POST(
			'/api/v1/facilities/{facility_id}/pharmacy/prescriptions/{prescription_id}/review',
			{
				params: { path: { facility_id, prescription_id: rx.entry.prescription_id } },
				body: {
					administrative: checks.administrative,
					pharmaceutical: checks.pharmaceutical,
					clinical: checks.clinical,
					note: checks.note.trim() || undefined
				}
			}
		);
		busy = false;
		if (!data) {
			failure = errorText(error);
			return;
		}
		dialog = null;
		show(data);
		await loadList();
	}

	async function dispense(e: SubmitEvent) {
		e.preventDefault();
		if (!rx) return;
		failure = null;
		busy = true;
		const { data, error } = await api.POST(
			'/api/v1/facilities/{facility_id}/pharmacy/prescriptions/{prescription_id}/dispense',
			{
				params: { path: { facility_id, prescription_id: rx.entry.prescription_id } },
				body: {
					items: rx.prescription.items.map((i) => ({
						prescription_item_id: i.id,
						quantity: (given[i.id]?.quantity ?? '').trim().replace(',', '.'),
						short_reason: given[i.id]?.short_reason.trim() || undefined
					})),
					received_by: handover.received_by,
					receiver_relation: handover.receiver_relation,
					counselled: handover.counselled,
					note: handover.note.trim() || undefined
				}
			}
		);
		busy = false;
		if (!data) {
			failure = errorText(error);
			return;
		}
		dialog = null;
		rx = data;
		await loadList();
	}

	function priceOf(drugId: string) {
		return rx?.prices.find((p) => p.drug_id === drugId);
	}

	const compoundName = (id: string) =>
		rx?.prescription.compounds.find((c) => c.id === id)?.name ?? 'racikan';

	function short(itemId: string, prescribed: string) {
		const q = Number((given[itemId]?.quantity ?? '').replace(',', '.'));
		return Number.isFinite(q) && q < Number(prescribed);
	}

	function tone(status: string) {
		if (status === 'reviewed') return 'primary' as const;
		if (status === 'dispensed') return 'success' as const;
		return 'neutral' as const;
	}

	const filters = [
		['all', 'Semua'],
		['submitted', 'Baru masuk'],
		['reviewed', 'Ditelaah'],
		['dispensed', 'Diserahkan']
	] as const;
</script>

<div class="flex flex-wrap items-end justify-between gap-3 print:hidden">
	<div>
		<h1 class="text-2xl font-extrabold">{t('nav.pharmacy')}</h1>
		<p class="text-sm text-muted-foreground">
			Resep masuk otomatis begitu pemeriksaan selesai atau dikirim dari bangsal. Hari ini dan yang
			belum diserahkan sejak kemarin, urut dari yang paling lama.
		</p>
	</div>
	<StatusFilter {filters} {counts} bind:value={filter} />
</div>

<FormError message={dialog ? null : failure} />

<div class="flex flex-wrap items-start gap-4">
	<section class="grid min-w-72 flex-[1_1_320px] gap-2 print:hidden" aria-label="Daftar resep">
		{#each shown as e (e.prescription_id)}
			<Button
				variant="outline"
				type="button"
				class="h-auto justify-stretch text-left font-normal whitespace-normal grid gap-1 rounded-xl border bg-card p-3 text-left transition-colors hover:bg-muted {selectedId ===
				e.prescription_id
					? 'border-primary ring-1 ring-primary'
					: ''}"
				onclick={() => open(e.prescription_id)}
			>
				<span class="flex items-center justify-between gap-2">
					<span class="font-mono font-bold">{e.queue_code}</span>
					<Badge tone={tone(e.status)}>{t(`prescription.status.${e.status}`)}</Badge>
				</span>
				<span class="font-semibold">{e.patient_name}</span>
				<span class="text-xs text-muted-foreground">
					{e.mrn} · {sexShort(e.sex)} · {e.age_years} th · {e.unit_name}
				</span>
				<span class="text-xs text-muted-foreground">
					{e.item_count} obat · {e.prescriber_name} · masuk {formatTime(e.submitted_at)}
				</span>
				{#if e.purpose !== 'treatment'}
					<span><Badge tone="primary">{t(`prescription.purpose.${e.purpose}`)}</Badge></span>
				{/if}
			</Button>
		{:else}
			<Empty.Root class="border bg-card p-4">
				<Empty.Description>Belum ada resep untuk ditampilkan.</Empty.Description>
			</Empty.Root>
		{/each}
	</section>

	<section class="grid min-w-0 flex-[999_1_560px] gap-4">
		{#if rx}
			<Card class="print:hidden" contentClass="flex flex-wrap items-start justify-between gap-3">
				<div class="grid gap-1">
					<h2 class="text-xl font-extrabold">{rx.patient.full_name}</h2>
					<p class="text-sm text-muted-foreground">
						No. RM {rx.patient.mrn} · {sexShort(rx.patient.sex)} · {rx.entry.age_years} th ({formatDate(
							rx.patient.birth_date
						)}) · {rx.entry.unit_name} · {rx.entry.prescriber_name}
					</p>
					<div class="flex flex-wrap gap-1.5">
						{#each rx.allergies as a (a.id)}
							<Badge tone="danger">Alergi: {a.substance}</Badge>
						{:else}
							<span class="text-xs text-muted-foreground">Tidak ada alergi tercatat</span>
						{/each}
					</div>
					{#if rx.diagnoses.length}
						<p class="text-sm">
							Diagnosis:
							{#each rx.diagnoses as d, n (d.id)}{n ? '; ' : ''}<span class="font-mono">
									{d.code}
								</span>
								{d.display}{/each}
						</p>
					{/if}
				</div>
				<div class="text-right">
					<p class="font-mono text-lg font-bold">{rx.entry.queue_code}</p>
					<Badge tone={tone(rx.entry.status)}>{t(`prescription.status.${rx.entry.status}`)}</Badge>
				</div>
			</Card>

			<Card title="Resep" description={rx.prescription.note ?? undefined}>
				<div class="overflow-x-auto print:hidden">
					<Table.Root class="w-full text-left text-sm">
						<Table.Header class="border-b text-muted-foreground">
							<Table.Row>
								<Table.Head class="px-2 py-2 font-medium">Obat</Table.Head>
								<Table.Head class="px-2 py-2 font-medium">Aturan pakai</Table.Head>
								<Table.Head class="px-2 py-2 font-medium">Diresepkan</Table.Head>
								<Table.Head class="px-2 py-2 font-medium">Harga satuan</Table.Head>
							</Table.Row>
						</Table.Header>
						<Table.Body class="divide-y">
							{#each rx.prescription.items as i (i.id)}
								<Table.Row class="align-top">
									<Table.Cell class="px-2 py-2">
										<span class="font-medium">{i.drug_name}</span>
										{#if i.compound_id}
											<span class="block text-xs text-muted-foreground">
												Bahan {compoundName(i.compound_id)}, {i.per_unit} per satuan
											</span>
										{/if}
										{#if i.instructions}<span class="block text-xs text-muted-foreground">
												{i.instructions}
											</span>{/if}
									</Table.Cell>
									<Table.Cell class="px-2 py-2">
										{i.dose}, {i.frequency} · {t(`route.${i.route}`)}
									</Table.Cell>
									<Table.Cell class="px-2 py-2 tabular-nums">
										{Number(i.quantity)}
										{priceOf(i.drug_id)?.unit ?? ''}
										{#if priceOf(i.drug_id)?.available != null && rx.entry.status !== 'dispensed'}
											<span
												class="block text-xs {Number(priceOf(i.drug_id)!.available) <
												Number(i.quantity)
													? 'text-destructive'
													: 'text-muted-foreground'}"
											>
												Stok depo {Number(priceOf(i.drug_id)!.available)}
											</span>
										{/if}
									</Table.Cell>
									<Table.Cell class="px-2 py-2 tabular-nums">
										{priceOf(i.drug_id) ? formatRupiah(priceOf(i.drug_id)!.price) : '-'}
									</Table.Cell>
								</Table.Row>
							{/each}
						</Table.Body>
					</Table.Root>
					{#each rx.prescription.compounds as c (c.id)}
						<p class="mt-3 rounded-lg border px-3 py-2 text-sm">
							<Badge tone="primary">{c.method}</Badge>
							<strong>{c.name}</strong>: buat {Number(c.quantity)}
							{c.unit}, {c.dose}, {c.frequency} · {t(`route.${c.route}`)}
							{#if c.instructions}<span class="text-muted-foreground">· {c.instructions}</span>{/if}
						</p>
					{/each}
				</div>

				<!-- Drug labels (etiket), printed on the label printer. -->
				<div class="hidden gap-3 print:grid">
					{#each lines as i (i.key)}
						<div class="break-inside-avoid rounded border border-black p-3 text-sm text-black">
							<p class="font-bold">{session.facility?.facility.name ?? ''}</p>
							<p>
								{formatDay(rx.entry.submitted_at)} · No. RM {rx.patient.mrn}
							</p>
							<p class="font-semibold">{rx.patient.full_name}</p>
							<p class="mt-1 text-base font-bold">{i.name}</p>
							<p class="text-base">{i.frequency} · {i.dose}</p>
							<p>{t(`route.${i.route}`)}{i.instructions ? ` · ${i.instructions}` : ''}</p>
						</div>
					{/each}
				</div>
			</Card>

			{#if rx.entry.status === 'submitted'}
				{#if canDispense}
					<div class="print:hidden">
						<Button onclick={() => openDialog('review')}>Telaah resep</Button>
					</div>
				{/if}
			{:else if rx.review}
				<p class="text-sm text-muted-foreground print:hidden">
					Ditelaah {rx.review.reviewer_name}, {formatDateTime(rx.review.reviewed_at)}{rx.review.note
						? `: ${rx.review.note}`
						: ''}
				</p>
			{/if}

			{#if rx.entry.status === 'reviewed' && canDispense}
				<div class="flex flex-wrap gap-2 print:hidden">
					<Button onclick={() => openDialog('dispense')}>Serahkan obat</Button>
					<Button variant="outline" onclick={() => window.print()}>Cetak etiket</Button>
				</div>
			{/if}

			{#if rx.dispense}
				<Card title="Sudah diserahkan" class="print:hidden">
					<p class="text-sm">
						{formatDateTime(rx.dispense.dispensed_at)} oleh {rx.dispense.dispenser_name}, diterima
						{rx.dispense.received_by} ({t(`receiver.${rx.dispense.receiver_relation}`)})
					</p>
					<ul class="mt-2 grid gap-1 text-sm">
						{#each rx.dispense.items as i (i.prescription_item_id)}
							<li class="flex flex-wrap justify-between gap-2">
								<span>
									{i.drug_name} · {Number(i.quantity)}
									{i.unit}{i.short_reason ? ` (kurang: ${i.short_reason})` : ''}
									{#if i.batches.length}
										<span class="block text-xs text-muted-foreground">
											Batch {i.batches
												.map((b) => `${b.batch_no} (${Number(b.quantity)})`)
												.join(', ')}
										</span>
									{/if}
								</span>
								<span class="tabular-nums">
									{formatRupiah((Number(i.unit_price) * Number(i.quantity)).toFixed(2))}
								</span>
							</li>
						{/each}
					</ul>
					{#if Number(rx.dispense.service_fee) > 0}
						<p class="mt-1 flex justify-between gap-2 text-sm">
							<span>Embalase dan tuslah</span>
							<span class="tabular-nums">{formatRupiah(rx.dispense.service_fee)}</span>
						</p>
					{/if}
					<p class="mt-2 text-right text-sm font-semibold tabular-nums">
						Total {formatRupiah(dispensedTotal.toFixed(2))}
					</p>
					<div class="mt-3 flex flex-wrap gap-2">
						<Button variant="outline" size="sm" onclick={() => window.print()}>Cetak etiket</Button>
						<Button
							variant="outline"
							size="sm"
							href={resolve('/(app)/medication/[visitId]', {
								visitId: rx.prescription.visit_id
							})}
						>
							Obat pasien dan retur
						</Button>
					</div>
				</Card>
				{#if canDispense}
					{#key rx.entry.prescription_id}
						<DrugClaim prescriptionId={rx.entry.prescription_id} />
					{/key}
				{/if}
			{/if}
		{:else}
			<Empty.Root class="border bg-card print:hidden">
				<Empty.Description>
					Pilih resep di daftar untuk menelaah atau menyerahkan obat.
				</Empty.Description>
			</Empty.Root>
		{/if}
	</section>
</div>

<Dialog
	open={dialog === 'review'}
	title="Telaah resep"
	description="Bila ada yang tidak sesuai, hubungi dokter penulis resep sebelum melanjutkan."
	error={failure}
	onclose={() => {
		dialog = null;
		failure = null;
	}}
>
	<form class="grid gap-3" onsubmit={review}>
		<label class="flex items-start gap-2 text-sm">
			<Checkbox bind:checked={checks.administrative} class="mt-0.5" />
			<span>Administratif sesuai: identitas pasien, dokter, tanggal resep</span>
		</label>
		<label class="flex items-start gap-2 text-sm">
			<Checkbox bind:checked={checks.pharmaceutical} class="mt-0.5" />
			<span>Farmasetik sesuai: bentuk sediaan, kekuatan, stabilitas, kompatibilitas</span>
		</label>
		<label class="flex items-start gap-2 text-sm">
			<Checkbox bind:checked={checks.clinical} class="mt-0.5" />
			<span>Klinis sesuai: dosis, duplikasi, interaksi, alergi, kontraindikasi</span>
		</label>
		<Field label="Catatan telaah" id="review_note">
			<Textarea id="review_note" bind:value={checks.note} rows={2} />
		</Field>
		<FormActions
			label="Simpan telaah"
			loading={busy}
			disabled={!checks.administrative || !checks.pharmaceutical || !checks.clinical}
			oncancel={() => (dialog = null)}
		/>
	</form>
</Dialog>

<Dialog
	open={dialog === 'dispense'}
	title="Penyerahan obat"
	description={rx ? `${rx.patient.full_name} · No. RM ${rx.patient.mrn}` : undefined}
	size="lg"
	error={failure}
	onclose={() => {
		dialog = null;
		failure = null;
	}}
>
	{#if rx}
		<form class="grid gap-4" onsubmit={dispense}>
			<ul class="grid gap-3">
				{#each rx.prescription.items as i (i.id)}
					{#if given[i.id]}
						<li class="grid gap-3 rounded-lg border p-3 sm:grid-cols-[1fr_auto]">
							<div class="text-sm">
								<p class="font-medium">
									{i.drug_name}
									{#if i.compound_id}<Badge>{compoundName(i.compound_id)}</Badge>{/if}
								</p>
								<p class="text-muted-foreground">
									{i.dose}, {i.frequency} · diresepkan {Number(i.quantity)}
									{priceOf(i.drug_id)?.unit ?? ''}
									{priceOf(i.drug_id)?.available != null
										? `· stok depo ${Number(priceOf(i.drug_id)!.available)}`
										: ''}
								</p>
							</div>
							<Input
								bind:value={given[i.id].quantity}
								inputmode="decimal"
								class="sm:w-24"
								aria-label="Jumlah diserahkan {i.drug_name}"
							/>
							{#if short(i.id, i.quantity)}
								<div class="sm:col-span-2">
									<Input
										bind:value={given[i.id].short_reason}
										placeholder="Alasan kurang, misal stok kosong"
										aria-label="Alasan kurang {i.drug_name}"
									/>
								</div>
							{/if}
						</li>
					{/if}
				{/each}
			</ul>
			<div class="grid gap-3 sm:grid-cols-2">
				<Field label="Diterima oleh" id="received_by">
					<Input id="received_by" bind:value={handover.received_by} required />
				</Field>
				<Field label="Hubungan dengan pasien" id="relation">
					<Select id="relation" bind:value={handover.receiver_relation}>
						{#each ['patient', 'family', 'other'] as r (r)}
							<option value={r}>{t(`receiver.${r}`)}</option>
						{/each}
					</Select>
				</Field>
			</div>
			<label class="flex items-start gap-2 text-sm">
				<Checkbox bind:checked={handover.counselled} class="mt-0.5" />
				<span>
					Informasi obat (PIO) sudah diberikan: cara pakai, waktu, efek samping, penyimpanan
				</span>
			</label>
			<Field label="Catatan" id="handover_note">
				<Input id="handover_note" bind:value={handover.note} />
			</Field>
			<p class="text-sm">
				Perkiraan biaya obat <strong class="tabular-nums">{formatRupiah(total.toFixed(2))}</strong>
				<span class="text-muted-foreground">
					· belum termasuk embalase dan tuslah, dibayar di kasir
				</span>
			</p>
			<FormActions
				label="Serahkan obat"
				loading={busy}
				disabled={!handover.counselled}
				oncancel={() => (dialog = null)}
			/>
		</form>
	{/if}
</Dialog>
