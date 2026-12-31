<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Outpatient cashier (approved design "Kasir"): visits of the day with
     what they owe, the invoice by group, payment in cash or by card on the
     EDC terminal or through the bank (virtual account, dynamic QRIS), the
     receipt and voiding. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatDateTime, formatRupiah, t } from '@rosela/i18n';
	import { Badge, Button, Card, Checkbox, Empty, Field, Input, Select, Table } from '@rosela/ui';
	import { resolve } from '$app/paths';
	import { api } from '#lib/api.js';
	import BankPayment from '#lib/components/bank-payment.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import { device } from '#lib/device.js';
	import { connectEvents } from '#lib/events.js';
	import { receiptLines } from '#lib/receipts.js';
	import { session } from '#lib/session.svelte.js';
	import Adjustments from './adjustments.svelte';
	import DepositDialog from './deposit-dialog.svelte';
	import { rupiahInput, rupiahValue } from './money.js';
	import Shift from './shift.svelte';

	type Entry = Schemas['CashierEntry'];
	const facility_id = session.facilityId!;
	const canPay = session.can('billing.invoice.manage');
	const canVoid = session.can('billing.invoice.void');

	let day = $state<Schemas['CashierDay'] | null>(null);
	let filter = $state<'unpaid' | 'paid' | 'waiting'>('unpaid');
	let selected = $state<string | null>(null);
	let invoice = $state<Schemas['Invoice'] | null>(null);
	let failure = $state<string | null>(null);
	let busy = $state(false);
	let method = $state<Schemas['PaymentMethod'] | 'bank'>('cash');
	let tendered = $state('');
	let edcReference = $state('');
	let voidReason = $state('');
	let voiding = $state(false);
	let bankReference = $state('');
	let deposit = $state<Schemas['PatientDeposit'] | null>(null);
	let depositDialog = $state<ReturnType<typeof DepositDialog>>();
	let guarantors = $state<Schemas['Guarantor'][]>([]);
	let useDeposit = $state(false);
	let fromDeposit = $state('');
	let owes = $state(false);
	let owed = $state('');
	let guarantor_id = $state('');
	let due_on = $state('');
	const methods = $derived(
		invoice?.visit.payer === 'bpjs'
			? ['bpjs']
			: useDeposit || owes
				? ['cash', 'edc', 'transfer']
				: ['cash', 'edc', 'transfer', 'bank']
	);
	$effect(() => {
		if (!methods.includes(method)) method = methods[0] as typeof method;
	});
	/** What is left to pay now after the deposit and what stays owed. */
	const rest = $derived(
		invoice
			? Number(invoice.total) -
					(useDeposit ? rupiahValue(fromDeposit) : 0) -
					(owes ? rupiahValue(owed) : 0)
			: 0
	);

	const entries = $derived(day?.entries ?? []);
	const groups = $derived({
		unpaid: entries.filter((e) => !e.waiting_for && e.invoice_status !== 'paid'),
		paid: entries.filter((e) => e.invoice_status === 'paid'),
		waiting: entries.filter((e) => e.waiting_for && e.invoice_status !== 'paid')
	});
	const receivedTotal = $derived((day?.received ?? []).reduce((s, r) => s + Number(r.amount), 0));
	const receivedCount = $derived((day?.received ?? []).reduce((s, r) => s + r.count, 0));
	const change = $derived.by(() => {
		if (!invoice) return null;
		if (!tendered.trim()) return null;
		return rupiahValue(tendered) - rest;
	});

	async function loadDay() {
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/billing/day', {
			params: { path: { facility_id } }
		});
		if (data) day = data;
		else failure = errorText(error);
	}

	async function open(e: Entry) {
		selected = e.visit_id;
		failure = null;
		invoice = null;
		voiding = false;
		voidReason = '';
		if (e.waiting_for) return;
		if (e.invoice_id && (e.invoice_status === 'paid' || !canPay)) {
			const { data, error } = await api.GET(
				'/api/v1/facilities/{facility_id}/invoices/{invoice_id}',
				{
					params: { path: { facility_id, invoice_id: e.invoice_id } }
				}
			);
			if (data) invoice = data;
			else failure = errorText(error);
			return;
		}
		if (!canPay) return;
		const { data, error } = await api.POST(
			'/api/v1/facilities/{facility_id}/visits/{visit_id}/invoice',
			{
				params: { path: { facility_id, visit_id: e.visit_id } }
			}
		);
		if (data) {
			invoice = data;
			tendered = edcReference = bankReference = '';
			resetParts();
			void loadDeposit(data.patient.id);
			method = data.visit.payer === 'bpjs' ? 'bpjs' : 'cash';
		} else failure = errorText(error);
		await loadDay();
	}

	function resetParts() {
		useDeposit = owes = false;
		fromDeposit = owed = guarantor_id = due_on = '';
	}

	async function loadDeposit(patient_id: string) {
		const { data } = await api.GET(
			'/api/v1/facilities/{facility_id}/patients/{patient_id}/deposit',
			{ params: { path: { facility_id, patient_id } } }
		);
		deposit = data ?? null;
	}

	/** Brings the open invoice up to date after its charges changed. */
	async function refresh() {
		if (!invoice) return;
		const { data, error } = await api.POST(
			'/api/v1/facilities/{facility_id}/visits/{visit_id}/invoice',
			{ params: { path: { facility_id, visit_id: invoice.visit.id } } }
		);
		if (data) invoice = data;
		else failure = errorText(error);
		await loadDay();
	}

	async function printReceipt() {
		if (!invoice?.payment) return;
		if (!device.isDesktop()) {
			window.print();
			return;
		}
		try {
			await device.printReceipt(
				receiptLines({
					facility: invoice.facility_name,
					number: invoice.number,
					patient_name: invoice.patient.full_name,
					mrn: invoice.patient.mrn,
					paid_at: formatDateTime(invoice.payment.received_at),
					lines: invoice.lines,
					total: invoice.total,
					method_label: t(`payment.method.${invoice.payment.method}`),
					tendered: invoice.payment.tendered,
					change: invoice.payment.change
				})
			);
		} catch (e) {
			failure = `Kuitansi belum tercetak: ${String(e)}`;
		}
	}

	$effect(() => {
		api
			.GET('/api/v1/facilities/{facility_id}/guarantors', { params: { path: { facility_id } } })
			.then(({ data }) => (guarantors = data?.items.filter((g) => g.is_active) ?? []));
	});

	$effect(() => {
		void loadDay();
		return connectEvents(
			{
				onEvent: (e) => {
					if (e.name === 'billing.changed') void loadDay();
				},
				onReconnect: () => void loadDay()
			},
			`/api/v1/facilities/${facility_id}/billing/events`
		);
	});

	async function pay(e: SubmitEvent) {
		e.preventDefault();
		if (!invoice) return;
		failure = null;
		busy = true;
		const { data, error } = await api.POST(
			'/api/v1/facilities/{facility_id}/invoices/{invoice_id}/pay',
			{
				params: { path: { facility_id, invoice_id: invoice.id } },
				body: {
					method: method as Schemas['PaymentMethod'],
					expected_total: invoice.total,
					tendered: method === 'cash' && rest > 0 ? rupiahInput(tendered) : undefined,
					edc_reference: method === 'edc' ? edcReference : undefined,
					bank_reference: method === 'transfer' ? bankReference : undefined,
					deposit_amount: useDeposit ? rupiahInput(fromDeposit) : undefined,
					receivable: owes
						? {
								amount: rupiahInput(owed),
								guarantor_id: guarantor_id || null,
								due_on: due_on || null
							}
						: undefined
				}
			}
		);
		busy = false;
		if (data) {
			invoice = data;
			resetParts();
		} else {
			failure = errorText(error);
			const code = (error as { error?: { code?: string } })?.error?.code;
			if (code === 'billing.total_changed') {
				const fresh = await api.GET('/api/v1/facilities/{facility_id}/invoices/{invoice_id}', {
					params: { path: { facility_id, invoice_id: invoice.id } }
				});
				if (fresh.data) invoice = fresh.data;
			}
		}
		await loadDay();
	}

	async function voidInvoice(e: SubmitEvent) {
		e.preventDefault();
		if (!invoice) return;
		busy = true;
		const { data, error } = await api.POST(
			'/api/v1/facilities/{facility_id}/invoices/{invoice_id}/void',
			{
				params: { path: { facility_id, invoice_id: invoice.id } },
				body: { reason: voidReason }
			}
		);
		busy = false;
		if (data) {
			invoice = data;
			voiding = false;
			voidReason = '';
		} else failure = errorText(error);
		await loadDay();
	}

	const tabs = [
		['unpaid', 'Menunggu pembayaran'],
		['waiting', 'Belum siap'],
		['paid', 'Lunas']
	] as const;
</script>

<div class="flex flex-wrap items-end justify-between gap-4 print:hidden">
	<div>
		<h1 class="text-2xl font-extrabold">Kasir</h1>
		<p class="text-sm text-muted-foreground">
			Pasien membayar sekali setelah pemeriksaan selesai dan obat diserahkan. Uang muka dan piutang
			bisa dipakai untuk sebagian tagihan.
		</p>
	</div>
	<div class="flex flex-wrap items-center gap-6 text-right">
		{#if canPay}
			<div class="flex gap-2">
				<Button size="sm" variant="outline" href={resolve('/(app)/cashier/estimate')}>
					Perkiraan biaya
				</Button>
				<Shift />
			</div>
		{/if}
		<div>
			<p class="text-xs text-muted-foreground">Diterima hari ini</p>
			<p class="font-heading text-xl font-extrabold tabular-nums">
				{formatRupiah(receivedTotal.toFixed(2))}
			</p>
		</div>
		<div>
			<p class="text-xs text-muted-foreground">Transaksi</p>
			<p class="font-heading text-xl font-extrabold tabular-nums">{receivedCount}</p>
		</div>
	</div>
</div>

<FormError message={failure} />

<div class="flex flex-wrap items-start gap-4">
	<section class="grid min-w-72 flex-[1_1_320px] gap-2 print:hidden" aria-label="Daftar pasien">
		<div class="flex flex-wrap gap-1.5" role="group" aria-label="Saring">
			{#each tabs as [key, label] (key)}
				<Button
					size="sm"
					variant={filter === key ? 'default' : 'outline'}
					onclick={() => (filter = key)}
				>
					{label} <span class="tabular-nums opacity-70">{groups[key].length}</span>
				</Button>
			{/each}
		</div>
		{#each groups[filter] as e (e.visit_id)}
			<Button
				variant="outline"
				type="button"
				class="h-auto justify-stretch text-left font-normal whitespace-normal flex items-center justify-between gap-3 rounded-xl border bg-card p-3 text-left transition-colors hover:bg-muted {selected ===
				e.visit_id
					? 'border-primary ring-1 ring-primary'
					: ''}"
				onclick={() => open(e)}
			>
				<span class="grid gap-0.5">
					<span class="font-semibold">{e.patient_name}</span>
					<span class="text-xs text-muted-foreground">
						{e.mrn} · {t(`payer.${e.payer}`)} · {e.unit_name} · {e.queue_code}
					</span>
				</span>
				<span class="text-right">
					{#if e.waiting_for}
						<Badge>{t(`billing.wait.${e.waiting_for}`)}</Badge>
					{:else if e.total != null}
						<span class="font-semibold tabular-nums">{formatRupiah(e.total)}</span>
					{:else}
						<span class="text-xs text-muted-foreground">Siap ditagih</span>
					{/if}
				</span>
			</Button>
		{:else}
			<Empty.Root class="border bg-card p-4">
				<Empty.Description>Tidak ada pasien di sini.</Empty.Description>
			</Empty.Root>
		{/each}
	</section>

	<section class="grid min-w-0 flex-[999_1_560px] gap-4">
		{#if invoice}
			<Card>
				<div class="grid gap-4">
					<header class="flex flex-wrap items-start justify-between gap-3">
						<div>
							<p class="hidden font-bold print:block">{invoice.facility_name}</p>
							<h2 class="text-lg font-bold">
								<span class="print:hidden">Rincian tagihan</span><span class="hidden print:inline">
									Kuitansi
								</span>
								{invoice.number}
							</h2>
							<p class="text-sm text-muted-foreground">
								{invoice.patient.full_name} · No. RM {invoice.patient.mrn} · {t(
									`payer.${invoice.visit.payer}`
								)} · {invoice.visit.unit_name}
							</p>
						</div>
						<Badge
							tone={invoice.status === 'paid'
								? 'success'
								: invoice.status === 'void'
									? 'danger'
									: 'neutral'}
						>
							{t(`invoice.status.${invoice.status}`)}
						</Badge>
					</header>

					<div class="overflow-x-auto">
						<Table.Root class="w-full text-left text-sm">
							<Table.Header class="border-b text-muted-foreground">
								<Table.Row>
									<Table.Head class="px-2 py-2 font-medium">Kelompok</Table.Head>
									<Table.Head class="px-2 py-2 font-medium">Layanan</Table.Head>
									<Table.Head class="px-2 py-2 text-right font-medium">Jml</Table.Head>
									<Table.Head class="px-2 py-2 text-right font-medium">Jumlah (Rp)</Table.Head>
								</Table.Row>
							</Table.Header>
							<Table.Body class="divide-y">
								{#each invoice.lines as l, n (n)}
									<Table.Row>
										<Table.Cell class="px-2 py-2 text-muted-foreground">
											{t(`line.kind.${l.kind}`)}
										</Table.Cell>
										<Table.Cell class="px-2 py-2">{l.description}</Table.Cell>
										<Table.Cell class="px-2 py-2 text-right tabular-nums">
											{Number(l.quantity)}
										</Table.Cell>
										<Table.Cell class="px-2 py-2 text-right tabular-nums">
											{formatRupiah(l.amount)}
										</Table.Cell>
									</Table.Row>
								{:else}
									<Table.Row>
										<Table.Cell colspan={4} class="px-2 py-4 text-center text-muted-foreground">
											Tidak ada biaya. Atur tarif otomatis poli di halaman Tarif.
										</Table.Cell>
									</Table.Row>
								{/each}
							</Table.Body>
							<Table.Footer>
								<Table.Row class="border-t">
									<Table.Cell colspan={3} class="px-2 py-3 font-semibold">Total dibayar</Table.Cell>
									<Table.Cell
										class="px-2 py-3 text-right font-heading text-xl font-extrabold tabular-nums"
									>
										{formatRupiah(invoice.total)}
									</Table.Cell>
								</Table.Row>
							</Table.Footer>
						</Table.Root>
					</div>

					{#if invoice.payment}
						<div class="grid gap-1 rounded-lg bg-muted p-3 text-sm">
							<p>
								{t(`payment.method.${invoice.payment.method}`)} · {formatDateTime(
									invoice.payment.received_at
								)} · kasir {invoice.payment.receiver_name}
							</p>
							{#if invoice.payment.method === 'cash'}
								<p class="tabular-nums">
									Diterima {formatRupiah(invoice.payment.tendered ?? '0')} · kembali {formatRupiah(
										invoice.payment.change ?? '0'
									)}
								</p>
							{:else if invoice.payment.method === 'bpjs'}
								<p>Dijamin BPJS dengan SEP kunjungan ini.</p>
							{:else if invoice.payment.method === 'transfer'}
								<p>Referensi transfer {invoice.payment.bank_reference}</p>
							{:else if invoice.payment.bank_reference}
								<p>Dikonfirmasi bank · referensi {invoice.payment.bank_reference}</p>
							{:else if invoice.payment.edc_reference}
								<p>Kode approval EDC {invoice.payment.edc_reference}</p>
							{/if}
							{#if Number(invoice.payment.deposit_amount)}
								<p class="tabular-nums">
									Dari uang muka {formatRupiah(invoice.payment.deposit_amount)}
								</p>
							{/if}
							{#if Number(invoice.payment.receivable_amount)}
								<p class="tabular-nums">
									Belum dibayar {formatRupiah(invoice.payment.receivable_amount)}, dicatat sebagai
									piutang
								</p>
							{/if}
						</div>
					{/if}
					{#if invoice.note}
						<p class="text-sm whitespace-pre-line text-muted-foreground">{invoice.note}</p>
					{/if}
					{#if invoice.status === 'void'}
						<p class="text-sm text-destructive">
							Dibatalkan {invoice.voided_at ? formatDateTime(invoice.voided_at) : ''}: {invoice.void_reason}
						</p>
					{/if}
				</div>
			</Card>

			{#if invoice.status === 'open' && session.can('billing.adjustment.manage')}
				{#key invoice.id}
					<Adjustments visit_id={invoice.visit.id} onchange={refresh} />
				{/key}
			{/if}

			{#if invoice.status === 'open' && canPay}
				<Card title="Metode pembayaran" class="print:hidden">
					<form class="grid gap-4" onsubmit={pay}>
						{#if invoice.visit.payer !== 'bpjs'}
							<div class="grid gap-3 rounded-lg border p-3 text-sm">
								<div class="flex flex-wrap items-center justify-between gap-2">
									<label class="flex items-center gap-2">
										<Checkbox
											bind:checked={useDeposit}
											disabled={!Number(deposit?.balance ?? 0)}
											onCheckedChange={(on: boolean) =>
												(fromDeposit = on
													? String(
															Math.min(Number(deposit?.balance ?? 0), Number(invoice?.total ?? 0))
														).replace('.', ',')
													: '')}
										/>
										Pakai uang muka (saldo {formatRupiah(deposit?.balance ?? '0')})
									</label>
									<Button
										size="sm"
										variant="ghost"
										onclick={() => invoice && depositDialog?.start(invoice.patient.id)}
									>
										Uang muka
									</Button>
								</div>
								{#if useDeposit}
									<Field label="Dari uang muka (Rp)" id="from-deposit">
										<Input
											id="from-deposit"
											bind:value={fromDeposit}
											inputmode="decimal"
											required
										/>
									</Field>
								{/if}
								<label class="flex items-center gap-2">
									<Checkbox bind:checked={owes} />
									Sebagian atau seluruhnya dibayar nanti
								</label>
								{#if owes}
									<div class="grid gap-3 sm:grid-cols-3">
										<Field label="Dibayar oleh" id="owed-by">
											<Select id="owed-by" bind:value={guarantor_id}>
												<option value="">Pasien</option>
												{#each guarantors as g (g.id)}
													<option value={g.id}>{g.name}</option>
												{/each}
											</Select>
										</Field>
										<Field label="Nominal (Rp)" id="owed">
											<Input id="owed" bind:value={owed} inputmode="decimal" required />
										</Field>
										<Field label="Jatuh tempo (opsional)" id="due">
											<Input id="due" type="date" bind:value={due_on} />
										</Field>
									</div>
								{/if}
								{#if useDeposit || owes}
									<p>
										Dibayar sekarang
										<strong class={['tabular-nums', { 'text-destructive': rest < 0 }]}>
											{formatRupiah(rest.toFixed(2))}
										</strong>
									</p>
								{/if}
							</div>
						{/if}
						<div class="flex flex-wrap gap-2" role="radiogroup" aria-label="Metode pembayaran">
							{#each methods as m (m)}
								<Button
									variant={method === m ? 'default' : 'outline'}
									role="radio"
									aria-checked={method === m}
									onclick={() => (method = m as Schemas['PaymentMethod'] | 'bank')}
								>
									{m === 'bank' ? 'Transfer bank atau QRIS' : t(`payment.method.${m}`)}
								</Button>
							{/each}
						</div>
						{#if rest <= 0 && (useDeposit || owes)}
							<p class="text-sm">Tidak ada yang perlu dibayar sekarang.</p>
						{:else if method === 'cash'}
							<div class="grid gap-3 sm:grid-cols-2 sm:items-end">
								<Field label="Uang diterima (Rp)" id="tendered">
									<Input id="tendered" bind:value={tendered} inputmode="numeric" required />
								</Field>
								<p class="text-sm">
									Kembalian
									<strong
										class="font-heading text-lg tabular-nums {change != null && change < 0
											? 'text-destructive'
											: ''}"
									>
										{change == null ? '-' : formatRupiah(change.toFixed(2))}
									</strong>
								</p>
							</div>
						{:else if method === 'bank'}
							<BankPayment
								{invoice}
								onpaid={async () => {
									const fresh = await api.GET(
										'/api/v1/facilities/{facility_id}/invoices/{invoice_id}',
										{ params: { path: { facility_id, invoice_id: invoice!.id } } }
									);
									if (fresh.data) invoice = fresh.data;
									await loadDay();
								}}
							/>
						{:else if method === 'bpjs'}
							<p class="text-sm">
								Kunjungan ini dijamin BPJS dengan SEP. Pasien tidak membayar; rincian ini menjadi
								dasar klaim.
							</p>
						{:else if method === 'transfer'}
							<Field label="Referensi transfer" id="transfer">
								<Input id="transfer" bind:value={bankReference} autocomplete="off" required />
							</Field>
							<p class="text-xs text-muted-foreground">
								Pastikan uangnya sudah terlihat di rekening fasilitas.
							</p>
						{:else}
							<Field label="Kode approval dari struk EDC" id="edc">
								<Input id="edc" bind:value={edcReference} autocomplete="off" required />
							</Field>
							<p class="text-xs text-muted-foreground">
								Jangan ketik nomor kartu. Rosela hanya menyimpan kode approval.
							</p>
						{/if}
						{#if method !== 'bank'}
							<div>
								<Button type="submit" loading={busy}>
									{method === 'bpjs' ? 'Selesaikan dengan SEP' : 'Terima pembayaran'}
								</Button>
							</div>
						{/if}
					</form>
				</Card>
			{/if}

			{#if invoice.status === 'paid'}
				<div class="flex flex-wrap gap-2 print:hidden">
					<Button onclick={printReceipt}>Cetak kuitansi</Button>
					{#if canVoid && !voiding}
						<Button variant="outline" onclick={() => (voiding = true)}>Batalkan tagihan</Button>
					{/if}
				</div>
				{#if voiding}
					<Card
						title="Batalkan tagihan"
						description="Uang dikembalikan di luar sistem. Setelah dibatalkan, tagihan baru dapat dibuat untuk kunjungan ini."
						class="print:hidden"
					>
						<form class="grid gap-3" onsubmit={voidInvoice}>
							<Field label="Alasan" id="void_reason">
								<Input id="void_reason" bind:value={voidReason} required />
							</Field>
							<div class="flex gap-2">
								<Button type="submit" variant="destructive" loading={busy}>Batalkan</Button>
								<Button variant="outline" onclick={() => (voiding = false)}>
									{t('action.cancel')}
								</Button>
							</div>
						</form>
					</Card>
				{/if}
			{/if}
		{:else if selected && groups.waiting.some((e) => e.visit_id === selected)}
			<Empty.Root class="border bg-card">
				<Empty.Description>
					Pasien ini belum bisa ditagih: {t(
						`billing.wait.${groups.waiting.find((e) => e.visit_id === selected)?.waiting_for}`
					).toLowerCase()}.
				</Empty.Description>
			</Empty.Root>
		{:else}
			<Empty.Root class="border bg-card print:hidden">
				<Empty.Description>Pilih pasien di daftar untuk menyiapkan tagihan.</Empty.Description>
			</Empty.Root>
		{/if}
	</section>
</div>

<DepositDialog bind:this={depositDialog} onsaved={(d) => (deposit = d)} />
