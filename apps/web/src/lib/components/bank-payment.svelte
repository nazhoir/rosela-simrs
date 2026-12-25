<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Paying an invoice through the bank: issue a closed-amount virtual
     account or a dynamic QRIS, show the number or the QR code to the
     patient, and follow the payment until the bank confirms it. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatDateTime, formatRupiah, t } from '@rosela/i18n';
	import { Badge, Button } from '@rosela/ui';
	import QRCode from 'qrcode';
	import { api } from '#lib/api.js';
	import FormError from '#lib/components/form-error.svelte';
	import { session } from '#lib/session.svelte.js';

	type Props = {
		invoice: Schemas['Invoice'];
		/** Called once the bank confirmed the payment. */
		onpaid: () => void;
	};
	let { invoice, onpaid }: Props = $props();

	const facility_id = session.facilityId!;
	let requests = $state<Schemas['BankPayment'][]>([]);
	let qr = $state<string | null>(null);
	let failure = $state<string | null>(null);
	let busy = $state(false);

	const pending = $derived(requests.find((r) => r.status === 'pending') ?? null);
	const mismatch = $derived(requests.find((r) => r.mismatch) ?? null);

	async function load() {
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/bank-payments', {
			params: { path: { facility_id }, query: { invoice_id: invoice.id } }
		});
		if (!data) {
			failure = errorText(error);
			return;
		}
		const wasPending = requests.some((r) => r.status === 'pending');
		requests = data.items;
		if (wasPending && data.items.some((r) => r.status === 'paid' && !r.mismatch)) onpaid();
	}

	$effect(() => {
		void invoice.id;
		void load();
		const timer = setInterval(() => {
			if (requests.some((r) => r.status === 'pending')) void load();
		}, 10_000);
		return () => clearInterval(timer);
	});

	$effect(() => {
		const content = pending?.qr_content;
		qr = null;
		if (content) {
			void QRCode.toDataURL(content, { margin: 1, width: 240 }).then((url) => (qr = url));
		}
	});

	async function issue(method: Schemas['BankMethod']) {
		busy = true;
		failure = null;
		const { error } = await api.POST(
			'/api/v1/facilities/{facility_id}/invoices/{invoice_id}/bank-payments',
			{
				params: { path: { facility_id, invoice_id: invoice.id } },
				body: { method, expected_total: invoice.total }
			}
		);
		busy = false;
		if (error) failure = errorText(error);
		await load();
	}

	async function check() {
		if (!pending) return;
		busy = true;
		const { data, error } = await api.POST(
			'/api/v1/facilities/{facility_id}/bank-payments/{payment_id}/check',
			{ params: { path: { facility_id, payment_id: pending.id } } }
		);
		busy = false;
		if (error) failure = errorText(error);
		else {
			failure = null;
			await load();
			if (data?.status === 'paid' && !data.mismatch) onpaid();
		}
	}

	async function cancel() {
		if (!pending) return;
		busy = true;
		const { error } = await api.POST(
			'/api/v1/facilities/{facility_id}/bank-payments/{payment_id}/cancel',
			{ params: { path: { facility_id, payment_id: pending.id } } }
		);
		busy = false;
		failure = error ? errorText(error) : null;
		await load();
	}
</script>

<div class="grid gap-3">
	<FormError message={failure} />
	{#if mismatch}
		<p class="rounded-lg bg-muted p-3 text-sm text-destructive">
			Bank menerima {formatRupiah(mismatch.amount)} lewat {t(`bank.method.${mismatch.method}`)},
			tetapi total tagihan berubah sesudahnya. Selesaikan selisihnya dengan pasien.
		</p>
	{/if}
	{#if pending}
		<div class="grid gap-2 rounded-lg border p-3 text-sm">
			<p class="flex items-center justify-between gap-2">
				<span class="font-semibold">{t(`bank.method.${pending.method}`)}</span>
				<Badge>{t(`bank.status.${pending.status}`)}</Badge>
			</p>
			<p class="font-heading text-2xl tabular-nums">{formatRupiah(pending.amount)}</p>
			{#if pending.virtual_account_no}
				<p>
					Nomor virtual account
					<strong class="block font-mono text-xl tracking-wider">
						{pending.virtual_account_no}
					</strong>
				</p>
			{/if}
			{#if qr}
				<img src={qr} alt="Kode QRIS untuk dibayar" class="h-60 w-60" />
			{/if}
			<p class="text-xs text-muted-foreground">
				Berlaku sampai {formatDateTime(pending.expires_at)}. Tagihan lunas otomatis setelah bank
				mengonfirmasi.
			</p>
			<div class="flex flex-wrap gap-2">
				<Button size="sm" onclick={check} loading={busy}>Periksa pembayaran</Button>
				<Button size="sm" variant="ghost" onclick={cancel} disabled={busy}>Batalkan</Button>
			</div>
		</div>
	{:else}
		<div class="flex flex-wrap gap-2">
			<Button variant="outline" onclick={() => issue('virtual_account')} loading={busy}>
				Buat virtual account
			</Button>
			<Button variant="outline" onclick={() => issue('qris')} loading={busy}>Tampilkan QRIS</Button>
		</div>
	{/if}
	{#if requests.some((r) => r.status !== 'pending')}
		<ul class="grid gap-1 text-xs text-muted-foreground">
			{#each requests.filter((r) => r.status !== 'pending') as r (r.id)}
				<li>
					{t(`bank.method.${r.method}`)}
					{r.reference} · {t(`bank.status.${r.status}`)} · {formatDateTime(r.created_at)}
				</li>
			{/each}
		</ul>
	{/if}
</div>
