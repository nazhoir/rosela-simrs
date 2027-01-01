<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Bank payments: reconciliation of the day's account statement with the
     virtual account and QRIS payments, and the facility's SNAP settings. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatDateTime, formatRupiah, t } from '@rosela/i18n';
	import {
		Badge,
		Button,
		Card,
		Checkbox,
		Dialog,
		Field,
		Input,
		Select,
		Table,
		Textarea
	} from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import Facts from '#lib/components/facts.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import { formatDate, formatTime, today } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';

	const facility_id = session.facilityId!;
	const can = {
		reconcile: session.can('billing.statement.reconcile'),
		manage: session.can('billing.gateway.manage')
	};

	let view = $state<'reconcile' | 'settings'>(can.reconcile ? 'reconcile' : 'settings');
	let day = $state(today());
	let rec = $state<Schemas['Reconciliation'] | null>(null);
	let payments = $state<Schemas['BankPayment'][]>([]);
	let failure = $state<string | null>(null);
	let saved = $state(false);
	let busy = $state(false);
	let editing = $state(false);

	async function loadRec() {
		const [r, p] = await Promise.all([
			api.GET('/api/v1/facilities/{facility_id}/payments/reconciliation', {
				params: { path: { facility_id }, query: { date: day } }
			}),
			api.GET('/api/v1/facilities/{facility_id}/bank-payments', {
				params: { path: { facility_id }, query: { date: day } }
			})
		]);
		if (r.data) rec = r.data;
		else failure = errorText(r.error);
		payments = (p.data?.items ?? []).filter((x) => x.status === 'paid');
	}
	$effect(() => {
		void day;
		if (view === 'reconcile' && can.reconcile) void loadRec();
	});

	async function fetchStatement() {
		busy = true;
		const { data, error } = await api.POST('/api/v1/facilities/{facility_id}/payments/statement', {
			params: { path: { facility_id } },
			body: { date: day }
		});
		busy = false;
		if (data) {
			rec = data;
			failure = null;
		} else failure = errorText(error);
	}

	async function setMatch(line: string, request_id: string | null) {
		const { data, error } = await api.PUT(
			'/api/v1/facilities/{facility_id}/payments/statement/{line_id}/match',
			{ params: { path: { facility_id, line_id: line } }, body: { request_id } }
		);
		if (data) {
			rec = data;
			failure = null;
		} else failure = errorText(error);
	}

	// ----- settings -----------------------------------------------------------------
	let form = $state({
		enabled: false,
		bank_name: '',
		base_url: '',
		client_key: '',
		client_secret: '',
		private_key: '',
		notify_secret: '',
		channel_id: '',
		partner_service_id: '',
		merchant_id: '',
		account_no: '',
		va_enabled: true,
		qris_enabled: true,
		transfer_enabled: false,
		valid_minutes: 60
	});
	let current = $state<Schemas['PaymentGatewaySettings'] | null>(null);
	async function loadSettings() {
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/payments/gateway', {
			params: { path: { facility_id } }
		});
		if (data) current = data;
		else failure = errorText(error);
	}
	$effect(() => {
		if (view === 'settings' && can.manage) void loadSettings();
	});
	function start() {
		if (!current) return;
		failure = null;
		saved = false;
		form = {
			...form,
			enabled: current.enabled,
			bank_name: current.bank_name,
			base_url: current.base_url,
			client_key: current.client_key,
			channel_id: current.channel_id,
			partner_service_id: current.partner_service_id,
			merchant_id: current.merchant_id,
			account_no: current.account_no,
			va_enabled: current.va_enabled,
			qris_enabled: current.qris_enabled,
			transfer_enabled: current.transfer_enabled,
			valid_minutes: current.valid_minutes,
			client_secret: '',
			private_key: '',
			notify_secret: ''
		};
		editing = true;
	}
	async function saveSettings(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const keep = (v: string) => (v.trim() === '' ? undefined : v);
		const { data, error } = await api.PUT('/api/v1/facilities/{facility_id}/payments/gateway', {
			params: { path: { facility_id } },
			body: {
				...form,
				valid_minutes: Number(form.valid_minutes),
				client_secret: keep(form.client_secret),
				private_key: keep(form.private_key),
				notify_secret: keep(form.notify_secret)
			}
		});
		busy = false;
		if (data) {
			failure = null;
			saved = true;
			editing = false;
			await loadSettings();
		} else {
			saved = false;
			failure = errorText(error);
		}
	}
</script>

<div class="flex flex-wrap items-end justify-between gap-4">
	<div>
		<h1 class="text-2xl font-extrabold">{t('nav.bank')}</h1>
		<p class="text-sm text-muted-foreground">
			Virtual account dan QRIS lewat SNAP Bank Indonesia, dicocokkan dengan mutasi rekening.
		</p>
	</div>
	<div class="flex flex-wrap gap-1.5">
		{#if can.reconcile}
			<Button
				size="sm"
				variant={view === 'reconcile' ? 'default' : 'outline'}
				onclick={() => (view = 'reconcile')}
			>
				Rekonsiliasi
			</Button>
		{/if}
		{#if can.manage}
			<Button
				size="sm"
				variant={view === 'settings' ? 'default' : 'outline'}
				onclick={() => (view = 'settings')}
			>
				Pengaturan bank
			</Button>
		{/if}
	</div>
</div>

<FormError message={editing ? null : failure} />

{#if view === 'reconcile'}
	<div class="flex flex-wrap items-end gap-3">
		<Field label="Tanggal" id="day"><Input id="day" type="date" bind:value={day} /></Field>
		<Button onclick={fetchStatement} loading={busy}>Ambil mutasi dari bank</Button>
	</div>
	{#if rec}
		<div class="grid gap-3 sm:grid-cols-3">
			<Card title="Uang masuk">
				<p class="font-heading text-2xl tabular-nums">{formatRupiah(rec.money_in)}</p>
			</Card>
			<Card title="Cocok dengan pembayaran">
				<p class="font-heading text-2xl tabular-nums">{formatRupiah(rec.matched)}</p>
			</Card>
			<Card title="Pembayaran belum ada di mutasi">
				<p class="font-heading text-2xl tabular-nums">{rec.unmatched_payments.length}</p>
			</Card>
		</div>
		<Card title="Mutasi rekening {formatDate(rec.date)}">
			<Table.Root class="w-full text-sm">
				<Table.Header class="text-left text-xs text-muted-foreground">
					<Table.Row>
						<Table.Head class="px-2 py-1">Jam</Table.Head>
						<Table.Head class="px-2 py-1">Keterangan</Table.Head>
						<Table.Head class="px-2 py-1 text-right">Jumlah</Table.Head>
						<Table.Head class="px-2 py-1">Pembayaran</Table.Head>
					</Table.Row>
				</Table.Header>
				<Table.Body>
					{#each rec.lines as l (l.id)}
						<Table.Row class="border-t align-top">
							<Table.Cell class="px-2 py-2 tabular-nums">{formatTime(l.booked_at)}</Table.Cell>
							<Table.Cell class="px-2 py-2">
								{l.description}
								<span class="block font-mono text-xs text-muted-foreground">
									{l.bank_reference}
								</span>
							</Table.Cell>
							<Table.Cell
								class="px-2 py-2 text-right tabular-nums {Number(l.amount) < 0
									? 'text-destructive'
									: ''}"
							>
								{formatRupiah(l.amount)}
							</Table.Cell>
							<Table.Cell class="px-2 py-2">
								{#if l.request_id}
									<Badge tone="success">{l.invoice_number ?? l.request_reference}</Badge>
									<Button size="sm" variant="ghost" onclick={() => setMatch(l.id, null)}>
										Lepas
									</Button>
								{:else if Number(l.amount) > 0}
									<Select
										aria-label="Cocokkan dengan pembayaran"
										value=""
										onchange={(ev: Event) => {
											const v = (ev.target as HTMLSelectElement).value;
											if (v) void setMatch(l.id, v);
										}}
									>
										<option value="">Belum cocok</option>
										{#each payments.filter((p) => p.amount === l.amount) as p (p.id)}
											<option value={p.id}>{p.invoice_number} · {p.patient_name}</option>
										{/each}
									</Select>
								{/if}
							</Table.Cell>
						</Table.Row>
					{:else}
						<Table.Row>
							<Table.Cell colspan={4} class="px-2 py-6 text-center text-muted-foreground">
								Belum ada mutasi untuk tanggal ini. Ambil mutasi dari bank.
							</Table.Cell>
						</Table.Row>
					{/each}
				</Table.Body>
			</Table.Root>
		</Card>
		{#if rec.unmatched_payments.length}
			<Card
				title="Pembayaran yang belum terlihat di mutasi"
				description="Biasanya muncul setelah bank membukukannya. Ambil mutasi lagi nanti."
			>
				<ul class="grid gap-1 text-sm">
					{#each rec.unmatched_payments as p (p.id)}
						<li>
							{p.invoice_number} · {p.patient_name} · {t(`bank.method.${p.method}`)}
							{formatRupiah(p.amount)}
							{p.paid_at ? `· ${formatDateTime(p.paid_at)}` : ''}
						</li>
					{/each}
				</ul>
			</Card>
		{/if}
	{/if}
{:else}
	<Card
		title="Pengaturan SNAP"
		description="Isi dari dokumen dan kredensial yang diberikan bank. Rahasia yang dikosongkan tidak diubah."
	>
		{#snippet actions()}
			<div class="flex items-center gap-3">
				<Badge tone={current?.enabled ? 'success' : 'neutral'}>
					{current?.enabled ? 'Aktif' : 'Nonaktif'}
				</Badge>
				<Button size="sm" variant="outline" disabled={!current} onclick={start}>
					Ubah pengaturan
				</Button>
			</div>
		{/snippet}
		{#if current}
			<Facts
				items={[
					['Nama bank', current.bank_name],
					['Alamat API bank', current.base_url],
					['Client key', current.client_key],
					['Client secret', current.has_client_secret ? 'Tersimpan' : null],
					['Private key RSA', current.has_private_key ? 'Tersimpan' : null],
					['Rahasia notifikasi', current.has_notify_secret ? 'Tersimpan' : null],
					['Channel ID', current.channel_id],
					['Kode perusahaan VA', current.partner_service_id],
					['Merchant ID QRIS', current.merchant_id],
					['Nomor rekening untuk mutasi', current.account_no],
					['Masa berlaku VA dan QRIS', `${current.valid_minutes} menit`],
					[
						'Cara bayar',
						[
							current.va_enabled && 'Virtual account',
							current.qris_enabled && 'QRIS dinamis',
							current.transfer_enabled && 'Transfer keluar'
						]
							.filter(Boolean)
							.join(', ')
					]
				]}
			/>
			<p class="mt-4 text-sm text-muted-foreground">
				Alamat notifikasi untuk bank: <span class="font-mono">{current.notify_path}</span>
				(di belakang alamat Rosela Anda).
			</p>
		{/if}
		{#if saved}<p class="mt-3 text-sm text-success" role="status">Tersimpan.</p>{/if}
	</Card>
{/if}

<Dialog
	bind:open={editing}
	title="Pengaturan SNAP"
	description="Rahasia yang dikosongkan tidak diubah."
	size="lg"
	error={failure}
	onclose={() => (failure = null)}
>
	<form class="grid gap-4" onsubmit={saveSettings} novalidate>
		<div class="grid gap-4 sm:grid-cols-2">
			<label class="flex items-center gap-2 text-sm sm:col-span-2">
				<Checkbox bind:checked={form.enabled} />
				Aktifkan pembayaran lewat bank
			</label>
			<Field label="Nama bank" id="g-bank"><Input id="g-bank" bind:value={form.bank_name} /></Field>
			<Field label="Alamat API bank" id="g-url">
				<Input id="g-url" bind:value={form.base_url} placeholder="https://..." />
			</Field>
			<Field label="Client key" id="g-key"><Input id="g-key" bind:value={form.client_key} /></Field>
			<Field label="Client secret" id="g-secret">
				<Input
					id="g-secret"
					type="password"
					bind:value={form.client_secret}
					placeholder={current?.has_client_secret ? 'Tersimpan' : ''}
					autocomplete="off"
				/>
			</Field>
			<div class="sm:col-span-2">
				<Field label="Private key RSA (PKCS#8 PEM)" id="g-pem">
					<Textarea
						id="g-pem"
						bind:value={form.private_key}
						rows={4}
						placeholder={current?.has_private_key ? 'Tersimpan' : '-----BEGIN PRIVATE KEY-----'}
					/>
				</Field>
			</div>
			<Field label="Rahasia notifikasi" id="g-notify">
				<Input
					id="g-notify"
					type="password"
					bind:value={form.notify_secret}
					placeholder={current?.has_notify_secret ? 'Tersimpan' : ''}
					autocomplete="off"
				/>
			</Field>
			<Field label="Channel ID" id="g-channel">
				<Input id="g-channel" bind:value={form.channel_id} />
			</Field>
			<Field label="Kode perusahaan VA (partner service ID)" id="g-psid">
				<Input id="g-psid" bind:value={form.partner_service_id} inputmode="numeric" />
			</Field>
			<Field label="Merchant ID QRIS" id="g-merchant">
				<Input id="g-merchant" bind:value={form.merchant_id} />
			</Field>
			<Field label="Nomor rekening untuk mutasi" id="g-account">
				<Input id="g-account" bind:value={form.account_no} inputmode="numeric" />
			</Field>
			<Field label="Masa berlaku VA dan QRIS (menit)" id="g-minutes">
				<Input id="g-minutes" type="number" min="5" bind:value={form.valid_minutes} />
			</Field>
			<label class="flex items-center gap-2 text-sm">
				<Checkbox bind:checked={form.va_enabled} /> Virtual account
			</label>
			<label class="flex items-center gap-2 text-sm">
				<Checkbox bind:checked={form.qris_enabled} /> QRIS dinamis
			</label>
			<label class="flex items-center gap-2 text-sm">
				<Checkbox bind:checked={form.transfer_enabled} /> Transfer keluar ke pemasok
			</label>
		</div>
		<FormActions loading={busy} oncancel={() => (editing = false)} />
	</form>
</Dialog>
