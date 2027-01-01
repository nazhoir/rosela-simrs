<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- INA-CBG claims: BPJS visits ready to be claimed, preparing a claim from
     the record, grouping it with E-Klaim, finalising and sending it, and
     the E-Klaim connection. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatDateTime, formatRupiah, t } from '@rosela/i18n';
	import { Badge, Button, Card, Checkbox, Dialog, Field, Input, Select, Table } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import Facts from '#lib/components/facts.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import { formatDate, monthStart, today } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';
	import Records from './records.svelte';
	import Snomed from './snomed.svelte';

	const facility_id = session.facilityId!;
	const can = {
		read: session.can('claim.claim.read'),
		code: session.can('claim.claim.code'),
		submit: session.can('claim.claim.submit'),
		manage: session.can('claim.setting.manage')
	};
	const tones: Record<Schemas['ClaimStatus'], 'neutral' | 'primary' | 'success' | 'danger'> = {
		draft: 'neutral',
		grouped: 'primary',
		final: 'primary',
		sent: 'success'
	};

	let view = $state<'claims' | 'records' | 'snomed' | 'settings'>(can.read ? 'claims' : 'settings');
	let from = $state(monthStart());
	let to = $state(today());
	let status = $state<'' | Schemas['ClaimStatus']>('');
	let overview = $state<Schemas['ClaimOverview'] | null>(null);
	let current = $state<Schemas['Claim'] | null>(null);
	let failure = $state<string | null>(null);
	let busy = $state(false);
	let editing = $state(false);

	async function load() {
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/claims', {
			params: {
				path: { facility_id },
				query: { from, to, status: status === '' ? undefined : status }
			}
		});
		if (data) {
			overview = data;
			failure = null;
			if (current) current = data.claims.find((c) => c.id === current?.id) ?? current;
		} else failure = errorText(error);
	}
	$effect(() => {
		void from;
		void to;
		void status;
		if (view === 'claims' && can.read) void load();
	});

	async function prepare(visit_id: string) {
		busy = true;
		const { data, error } = await api.POST('/api/v1/facilities/{facility_id}/claims', {
			params: { path: { facility_id } },
			body: { visit_id }
		});
		busy = false;
		if (data) {
			current = data;
			failure = null;
			await load();
		} else failure = errorText(error);
	}

	async function act(action: 'group' | 'final' | 'reopen' | 'send') {
		if (!current) return;
		busy = true;
		const path = { facility_id, claim_id: current.id };
		const res =
			action === 'group'
				? await api.POST('/api/v1/facilities/{facility_id}/claims/{claim_id}/group', {
						params: { path }
					})
				: action === 'final'
					? await api.POST('/api/v1/facilities/{facility_id}/claims/{claim_id}/final', {
							params: { path }
						})
					: action === 'reopen'
						? await api.POST('/api/v1/facilities/{facility_id}/claims/{claim_id}/reopen', {
								params: { path }
							})
						: await api.POST('/api/v1/facilities/{facility_id}/claims/{claim_id}/send', {
								params: { path }
							});
		busy = false;
		if (res.data) {
			current = res.data;
			failure = null;
			await load();
		} else failure = errorText(res.error);
	}

	// ----- settings -----------------------------------------------------------------
	let form = $state({
		enabled: false,
		url: '',
		encryption_key: '',
		coder_nik: '',
		tariff_code: ''
	});
	let settings = $state<Schemas['EklaimSettings'] | null>(null);
	let saved = $state(false);
	async function loadSettings() {
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/claims/eklaim', {
			params: { path: { facility_id } }
		});
		if (data) settings = data;
		else failure = errorText(error);
	}
	$effect(() => {
		if (view === 'settings' && can.manage) void loadSettings();
	});
	function start() {
		if (!settings) return;
		failure = null;
		saved = false;
		form = {
			enabled: settings.enabled,
			url: settings.url,
			encryption_key: '',
			coder_nik: settings.coder_nik,
			tariff_code: settings.tariff_code
		};
		editing = true;
	}
	async function saveSettings(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const { data, error } = await api.PUT('/api/v1/facilities/{facility_id}/claims/eklaim', {
			params: { path: { facility_id } },
			body: {
				...form,
				encryption_key: form.encryption_key.trim() === '' ? undefined : form.encryption_key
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
		<h1 class="text-2xl font-extrabold">{t('nav.claims')}</h1>
		<p class="text-sm text-muted-foreground">
			Klaim pasien BPJS disiapkan dari rekam medis, di-grouping dengan E-Klaim, lalu dikirim ke BPJS
			Kesehatan.
		</p>
	</div>
	<div class="flex flex-wrap gap-1.5">
		{#if can.read}
			<Button
				size="sm"
				variant={view === 'claims' ? 'default' : 'outline'}
				onclick={() => (view = 'claims')}
			>
				Klaim
			</Button>
			<Button
				size="sm"
				variant={view === 'records' ? 'default' : 'outline'}
				onclick={() => (view = 'records')}
			>
				Rekam medis ke BPJS
			</Button>
			<Button
				size="sm"
				variant={view === 'snomed' ? 'default' : 'outline'}
				onclick={() => (view = 'snomed')}
			>
				Istilah SNOMED CT
			</Button>
		{/if}
		{#if can.manage}
			<Button
				size="sm"
				variant={view === 'settings' ? 'default' : 'outline'}
				onclick={() => (view = 'settings')}
			>
				Pengaturan E-Klaim
			</Button>
		{/if}
	</div>
</div>

<FormError message={editing ? null : failure} />

{#if view === 'records'}
	<Records />
{:else if view === 'snomed'}
	<Snomed />
{:else if view === 'claims'}
	<div class="flex flex-wrap items-end gap-3">
		<Field label="Pulang dari" id="from"><Input id="from" type="date" bind:value={from} /></Field>
		<Field label="Sampai" id="to"><Input id="to" type="date" bind:value={to} /></Field>
		<Field label="Status" id="status">
			<Select id="status" bind:value={status}>
				<option value="">Semua</option>
				{#each ['draft', 'grouped', 'final', 'sent'] as s (s)}
					<option value={s}>{t(`claim.status.${s}`)}</option>
				{/each}
			</Select>
		</Field>
	</div>

	{#if overview}
		<div class="grid gap-3 sm:grid-cols-4">
			{#each overview.totals as total (total.status)}
				<Card title={t(`claim.status.${total.status}`)}>
					<p class="font-heading text-2xl tabular-nums">{total.count}</p>
					<p class="text-sm text-muted-foreground tabular-nums">
						Tarif RS {formatRupiah(total.total)} · INA-CBG {formatRupiah(total.cbg_tariff)}
					</p>
				</Card>
			{/each}
		</div>

		<div class="grid gap-4 lg:grid-cols-[minmax(0,1fr)_minmax(0,1.2fr)]">
			<div class="grid content-start gap-4">
				{#if can.code}
					<Card title="Siap diklaim">
						<ul class="grid gap-1 text-sm">
							{#each overview.candidates as c (c.visit_id)}
								<li class="flex items-center justify-between gap-2 rounded-md px-2 py-1.5">
									<span>
										<strong>{c.patient_name}</strong> · {c.mrn}
										<span class="block text-xs text-muted-foreground">
											SEP {c.sep_number} · {t(
												c.service === 'inpatient'
													? 'claim.care_kind.inpatient'
													: 'claim.care_kind.outpatient'
											)} · {formatDate(c.day)}
										</span>
									</span>
									<Button
										size="sm"
										variant="outline"
										disabled={busy}
										onclick={() => prepare(c.visit_id)}
									>
										Siapkan
									</Button>
								</li>
							{:else}
								<li class="text-muted-foreground">Tidak ada kunjungan BPJS yang menunggu klaim.</li>
							{/each}
						</ul>
					</Card>
				{/if}
				<Card title="Daftar klaim">
					<ul class="grid gap-1 text-sm">
						{#each overview.claims as c (c.id)}
							<li>
								<Button
									variant="ghost"
									type="button"
									class="h-auto justify-stretch text-left font-normal whitespace-normal w-full rounded-md px-2 py-1.5 text-left hover:bg-muted {current?.id ===
									c.id
										? 'bg-secondary'
										: ''}"
									onclick={() => (current = c)}
								>
									<span class="flex items-center justify-between gap-2">
										<strong>{c.patient_name}</strong>
										<Badge tone={tones[c.status]}>{t(`claim.status.${c.status}`)}</Badge>
									</span>
									<span class="block text-xs text-muted-foreground">
										SEP {c.sep_number} · {t(`claim.care_kind.${c.care_kind}`)} · pulang
										{formatDate(c.discharged_on)}
										{c.cbg_code ? `· ${c.cbg_code}` : ''}
									</span>
								</Button>
							</li>
						{:else}
							<li class="text-muted-foreground">Belum ada klaim pada periode ini.</li>
						{/each}
					</ul>
				</Card>
			</div>

			{#if current}
				<Card title="Klaim {current.patient_name}">
					<div class="grid gap-3 text-sm">
						<div class="flex flex-wrap items-center gap-2">
							<Badge tone={tones[current.status]}>{t(`claim.status.${current.status}`)}</Badge>
							<span class="text-muted-foreground">
								{current.mrn} · kartu {current.card_number} · SEP {current.sep_number}
							</span>
						</div>
						<dl class="grid grid-cols-[auto_1fr] gap-x-4 gap-y-1">
							<dt class="text-muted-foreground">Jenis rawat</dt>
							<dd>{t(`claim.care_kind.${current.care_kind}`)} · kelas {current.care_class}</dd>
							<dt class="text-muted-foreground">Tanggal</dt>
							<dd>{formatDate(current.admitted_on)} sampai {formatDate(current.discharged_on)}</dd>
							<dt class="text-muted-foreground">Cara pulang</dt>
							<dd>{t(`claim.discharge.${current.discharge_status}`)}</dd>
							<dt class="text-muted-foreground">DPJP</dt>
							<dd>{current.dpjp_name || '-'}</dd>
							<dt class="text-muted-foreground">Diagnosis (ICD-10)</dt>
							<dd class="font-mono">{current.diagnoses.join(', ')}</dd>
							<dt class="text-muted-foreground">Prosedur (ICD-9-CM)</dt>
							<dd class="font-mono">{current.procedures.join(', ') || '-'}</dd>
						</dl>
						<Table.Root class="w-full">
							<Table.Header class="text-left text-xs text-muted-foreground">
								<Table.Row>
									<Table.Head class="py-1">Tarif rumah sakit</Table.Head>
									<Table.Head class="py-1 text-right">Jumlah</Table.Head>
								</Table.Row>
							</Table.Header>
							<Table.Body>
								{#each current.tariffs as tariff (tariff.category)}
									<Table.Row class="border-t">
										<Table.Cell class="py-1">{t(`claim.tariff.${tariff.category}`)}</Table.Cell>
										<Table.Cell class="py-1 text-right tabular-nums">
											{formatRupiah(tariff.amount)}
										</Table.Cell>
									</Table.Row>
								{/each}
								<Table.Row class="border-t font-semibold">
									<Table.Cell class="py-1">Total</Table.Cell>
									<Table.Cell class="py-1 text-right tabular-nums">
										{formatRupiah(current.total)}
									</Table.Cell>
								</Table.Row>
							</Table.Body>
						</Table.Root>
						{#if current.cbg_code}
							<div class="rounded-md bg-muted p-3">
								<p>
									<strong class="font-mono">{current.cbg_code}</strong>
									{current.cbg_description}
								</p>
								<p class="tabular-nums">
									Tarif INA-CBG {formatRupiah(current.cbg_tariff ?? '0')}
									{#if current.cbg_tariff}
										· selisih {formatRupiah(
											(Number(current.cbg_tariff) - Number(current.total)).toFixed(2)
										)}
									{/if}
								</p>
								{#if current.grouped_at}
									<p class="text-xs text-muted-foreground">
										Grouping {formatDateTime(current.grouped_at)}
										{current.final_at ? `· final ${formatDateTime(current.final_at)}` : ''}
										{current.sent_at ? `· terkirim ${formatDateTime(current.sent_at)}` : ''}
									</p>
								{/if}
							</div>
						{/if}
						<div class="flex flex-wrap gap-2">
							{#if can.code && (current.status === 'draft' || current.status === 'grouped')}
								<Button
									variant="outline"
									disabled={busy}
									onclick={() => prepare(current!.visit_id)}
								>
									Siapkan ulang dari rekam medis
								</Button>
								<Button loading={busy} onclick={() => act('group')}>Grouping</Button>
							{/if}
							{#if can.submit && current.status === 'grouped'}
								<Button variant="outline" disabled={busy} onclick={() => act('final')}>
									Finalkan
								</Button>
							{/if}
							{#if can.submit && current.status === 'final'}
								<Button variant="outline" disabled={busy} onclick={() => act('reopen')}>
									Buka kembali
								</Button>
								<Button loading={busy} onclick={() => act('send')}>Kirim ke BPJS</Button>
							{/if}
						</div>
					</div>
				</Card>
			{/if}
		</div>
	{/if}
{:else if can.manage}
	<Card title="Koneksi E-Klaim">
		{#snippet actions()}
			<div class="flex items-center gap-3">
				<Badge tone={settings?.enabled ? 'success' : 'neutral'}>
					{settings?.enabled ? 'Aktif' : 'Nonaktif'}
				</Badge>
				<Button size="sm" variant="outline" disabled={!settings} onclick={start}>
					Ubah pengaturan
				</Button>
			</div>
		{/snippet}
		{#if settings}
			<Facts
				items={[
					['Alamat web service', settings.url],
					['Kunci enkripsi', settings.has_key ? 'Tersimpan' : null],
					['NIK koder', settings.coder_nik],
					['Kode tarif INA-CBG', settings.tariff_code]
				]}
			/>
		{/if}
		{#if saved}<p class="mt-3 text-sm text-success" role="status">Tersimpan.</p>{/if}
	</Card>
{/if}

<Dialog
	bind:open={editing}
	title="Koneksi E-Klaim"
	error={failure}
	onclose={() => (failure = null)}
>
	<form class="grid gap-3" onsubmit={saveSettings}>
		<label class="flex items-center gap-2 text-sm">
			<Checkbox bind:checked={form.enabled} /> Aktifkan E-Klaim
		</label>
		<Field label="Alamat web service E-Klaim" id="eklaim-url">
			<Input
				id="eklaim-url"
				placeholder="http://eklaim.rumahsakit.local/E-Klaim/ws.php"
				bind:value={form.url}
			/>
		</Field>
		<Field
			label={settings?.has_key ? 'Kunci enkripsi (kosongkan bila tidak diganti)' : 'Kunci enkripsi'}
			id="eklaim-key"
		>
			<Input id="eklaim-key" type="password" autocomplete="off" bind:value={form.encryption_key} />
		</Field>
		<div class="grid gap-3 sm:grid-cols-2">
			<Field label="NIK koder" id="coder-nik">
				<Input id="coder-nik" inputmode="numeric" bind:value={form.coder_nik} />
			</Field>
			<Field label="Kode tarif INA-CBG" id="tariff-code">
				<Input id="tariff-code" placeholder="CS" bind:value={form.tariff_code} />
			</Field>
		</div>
		<FormActions loading={busy} oncancel={() => (editing = false)} />
	</form>
</Dialog>
