<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- One sample from intake to certificate: results, checking, payment, and
     the certificate as it is printed. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatRupiah, t } from '@rosela/i18n';
	import { Alert, Badge, Button, Card, Dialog, Field, Input, Textarea } from '@rosela/ui';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import Letterhead from '#lib/components/letterhead.svelte';
	import PayFields from '#lib/components/pay-fields.svelte';
	import { newPay, payBody } from '#lib/components/pay-fields.js';
	import ReasonDialog from '#lib/components/reason-dialog.svelte';
	import { given } from '#lib/forms.js';
	import { dayOf, formatDate } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';
	import AcceptDialog from '../accept-dialog.svelte';
	import { categoryText, limitText, statusTones } from '../envlab.js';
	import SampleDialog from '../sample-dialog.svelte';

	type Detail = Schemas['EnvSampleDetail'];
	const path = $derived({ facility_id: session.facilityId!, sample_id: page.params.sampleId! });
	const manages = session.can('envlab.sample.manage');
	const validates = session.can('envlab.result.validate');
	const collects = session.can('envlab.payment.record');
	let detail = $state<Detail | null>(null);
	let results = $state<Record<string, string>>({});
	let failure = $state<string | null>(null);
	let busy = $state(false);
	type Step = 'edit' | 'accept' | 'refuse' | 'return' | 'release' | 'pay' | 'unpay';
	let dialog = $state<Step | null>(null);
	let conclusion = $state('');
	let pay = $state(newPay('cash'));
	const s = $derived(detail?.sample);
	const entering = $derived(manages && s?.status === 'testing');
	const place = $derived(session.facility?.facility.regency);

	function show(d: Detail) {
		detail = d;
		results = Object.fromEntries(d.tests.map((x) => [x.parameter_id, x.result ?? '']));
	}
	$effect(() => {
		api
			.GET('/api/v1/facilities/{facility_id}/env-lab/samples/{sample_id}', { params: { path } })
			.then(({ data, error }) => {
				if (data) show(data);
				failure = data ? null : errorText(error);
			});
	});

	function ask(step: Step) {
		failure = null;
		dialog = step;
	}

	/** Shows what came back; returns the text of an error. */
	function take(r: { data?: Detail; error?: unknown }): string | null {
		busy = false;
		failure = r.data ? null : errorText(r.error);
		if (!r.data) return failure;
		show(r.data);
		dialog = null;
		return null;
	}
	const params = $derived({ path });

	async function saveResults(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		take(
			await api.PUT('/api/v1/facilities/{facility_id}/env-lab/samples/{sample_id}/results', {
				params,
				body: {
					results: Object.entries(results).map(([parameter_id, v]) => ({
						parameter_id,
						result: given(v)
					}))
				}
			})
		);
	}
	async function verify() {
		busy = true;
		take(
			await api.POST('/api/v1/facilities/{facility_id}/env-lab/samples/{sample_id}/verify', {
				params
			})
		);
	}
	async function release(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		take(
			await api.POST('/api/v1/facilities/{facility_id}/env-lab/samples/{sample_id}/release', {
				params,
				body: { conclusion: given(conclusion) }
			})
		);
	}
	async function takePayment(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		take(
			await api.POST('/api/v1/facilities/{facility_id}/env-lab/samples/{sample_id}/pay', {
				params,
				body: { paid_on: pay.day, ...payBody(pay) }
			})
		);
	}
	const refuse = async (reason: string) =>
		take(
			await api.POST('/api/v1/facilities/{facility_id}/env-lab/samples/{sample_id}/refuse', {
				params,
				body: { reason }
			})
		);
	const sendBack = async (reason: string) =>
		take(
			await api.POST('/api/v1/facilities/{facility_id}/env-lab/samples/{sample_id}/return', {
				params,
				body: { reason }
			})
		);
	const unpay = async (reason: string) =>
		take(
			await api.POST('/api/v1/facilities/{facility_id}/env-lab/samples/{sample_id}/pay/void', {
				params,
				body: { reason }
			})
		);
</script>

{#snippet facts(x: Schemas['EnvSample'])}
	{#each [['Pelanggan', x.customer], ['Alamat', x.customer_address], ['Jenis sampel', x.sample_kind], ['Uraian', x.description], ['Lokasi pengambilan', x.location], ['Diambil', [x.sampled_on ? formatDate(x.sampled_on) : null, x.sampled_by]
				.filter(Boolean)
				.join(', ')], ['Diterima', formatDate(x.received_on)], ['Jumlah', x.quantity], ['Wadah', [x.container, x.condition]
				.filter(Boolean)
				.join(', ')], ['Acuan baku mutu', x.standard]] as [label, value] (label)}
		{#if value}
			<div class="grid grid-cols-[10rem_1fr] gap-2">
				<dt class="text-muted-foreground print:text-black">{label}</dt>
				<dd>{value}</dd>
			</div>
		{/if}
	{/each}
{/snippet}

{#if !dialog}<FormError message={failure} />{/if}
{#if detail && s}
	<div class="flex flex-wrap items-start justify-between gap-3 print:hidden">
		<div class="grid gap-1">
			<h1 class="text-2xl font-extrabold">Sampel {s.number}</h1>
			<p class="flex flex-wrap items-center gap-2 text-sm">
				<Badge tone={statusTones[s.status]}>{t(`envlab.status.${s.status}`)}</Badge>
				{[
					s.analyst_name ? `Analis ${s.analyst_name}` : null,
					s.due_on ? `target ${formatDate(s.due_on)}` : null
				]
					.filter(Boolean)
					.join(', ')}
			</p>
		</div>
		<div class="flex flex-wrap gap-2">
			<Button variant="ghost" href={resolve('/(app)/environment-lab')}>Daftar sampel</Button>
			{#if manages && s.status === 'received'}
				<Button variant="outline" onclick={() => ask('edit')}>Ubah</Button>
				<Button variant="outline" onclick={() => ask('refuse')}>Tidak dapat diuji</Button>
				<Button onclick={() => ask('accept')}>Terima untuk diuji</Button>
			{/if}
			{#if validates && (s.status === 'testing' || s.status === 'verified')}
				<Button variant="outline" onclick={() => ask('return')}>Kembalikan ke analis</Button>
			{/if}
			{#if validates && s.status === 'testing'}
				<Button loading={busy} disabled={s.tested < s.tests} onclick={verify}>
					Verifikasi hasil
				</Button>
			{/if}
			{#if validates && s.status === 'verified'}
				<Button onclick={() => ask('release')}>Validasi dan terbitkan</Button>
			{/if}
			{#if s.status === 'released'}
				<Button onclick={() => window.print()}>Cetak sertifikat</Button>
			{/if}
		</div>
	</div>

	{#if s.refuse_reason}
		<Alert tone="danger">Tidak dapat diuji: {s.refuse_reason}</Alert>
	{/if}
	{#if s.return_reason}
		<Alert tone="info">Dikembalikan ke analis: {s.return_reason}</Alert>
	{/if}

	<Card class="print:hidden" title="Data sampel">
		<dl class="grid gap-1 text-sm">{@render facts(s)}</dl>
		{#if s.note}<p class="mt-2 text-sm">{s.note}</p>{/if}
	</Card>

	{#if detail.tests.length}
		<Card class="print:hidden" title="Hasil uji">
			<form class="grid gap-3" onsubmit={saveResults}>
				{#each detail.tests as x (x.parameter_id)}
					<div class="grid items-end gap-2 border-b pb-3 sm:grid-cols-[1fr_12rem_8rem]">
						<div class="text-sm">
							<p class="font-medium">{x.name}</p>
							<p class="text-muted-foreground">
								{[categoryText(x.category), x.method, `baku mutu ${limitText(x)}`]
									.filter(Boolean)
									.join(' · ')}
							</p>
						</div>
						{#if entering}
							<Field label={`Hasil${x.unit ? ` (${x.unit})` : ''}`} id={x.parameter_id}>
								<Input
									id={x.parameter_id}
									aria-label={`Hasil ${x.name}`}
									maxlength={60}
									bind:value={results[x.parameter_id]}
								/>
							</Field>
						{:else}
							<p class="text-sm font-semibold tabular-nums">{x.result ?? '-'} {x.unit ?? ''}</p>
						{/if}
						<div>
							{#if x.meets != null}
								<Badge tone={x.meets ? 'success' : 'danger'}>
									{x.meets ? 'Memenuhi' : 'Tidak memenuhi'}
								</Badge>
							{/if}
						</div>
					</div>
				{/each}
				{#if entering}
					<div><Button type="submit" loading={busy}>Simpan hasil</Button></div>
				{/if}
			</form>
			{#if s.conclusion}<p class="mt-3 text-sm">Kesimpulan: {s.conclusion}</p>{/if}
		</Card>
	{/if}

	{#if Number(s.total) > 0}
		<Card class="print:hidden" title="Biaya">
			<div class="flex flex-wrap items-center gap-3 text-sm">
				<strong class="tabular-nums">{formatRupiah(s.total)}</strong>
				{#if s.paid_on}
					<Badge tone="success">Lunas</Badge>
					{s.payment_number}, {formatDate(s.paid_on)}
					{#if collects}
						<Button size="sm" variant="ghost" onclick={() => ask('unpay')}>
							Batalkan pembayaran
						</Button>
					{/if}
				{:else}
					<Badge>Belum dibayar</Badge>
					{#if collects}
						<Button size="sm" onclick={() => ask('pay')}>Terima pembayaran</Button>
					{/if}
				{/if}
			</div>
		</Card>
	{/if}

	{#if s.status === 'released' && s.released_at}
		<!-- On the printer only. -->
		<article class="hidden gap-4 text-sm text-black print:grid">
			<Letterhead />
			<div class="text-center">
				<h2 class="font-heading text-lg font-bold uppercase underline">Sertifikat hasil uji</h2>
				<p>Nomor: {s.number}</p>
			</div>
			<dl class="grid gap-1">{@render facts(s)}</dl>
			<table class="w-full border-collapse [&_td]:border [&_td]:p-1 [&_th]:border [&_th]:p-1">
				<thead>
					<tr class="text-left">
						<th>Parameter</th><th>Satuan</th><th>Hasil</th><th>Baku mutu</th><th>Metode</th>
						<th>Keterangan</th>
					</tr>
				</thead>
				<tbody>
					{#each detail.tests as x (x.parameter_id)}
						<tr>
							<td>{x.name}</td><td>{x.unit ?? '-'}</td><td>{x.result}</td><td>{limitText(x)}</td>
							<td>{x.method ?? '-'}</td>
							<td>{x.meets == null ? '-' : x.meets ? 'Memenuhi' : 'Tidak memenuhi'}</td>
						</tr>
					{/each}
				</tbody>
			</table>
			{#if s.conclusion}<p>Kesimpulan: {s.conclusion}</p>{/if}
			<p>Hasil ini hanya berlaku untuk sampel yang diuji.</p>
			<div class="ml-auto grid min-w-52 text-center">
				<p>{place ? `${place}, ` : ''}{formatDate(dayOf(s.released_at))}</p>
				<div class="h-20"></div>
				<p class="font-semibold underline">{s.released_by_name}</p>
			</div>
		</article>
	{/if}

	{#if dialog === 'edit'}
		<SampleDialog current={s} onclose={() => (dialog = null)} saved={show} />
	{:else if dialog === 'accept'}
		<AcceptDialog sample={s} onclose={() => (dialog = null)} saved={show} />
	{:else if dialog === 'refuse'}
		<ReasonDialog
			title="Sampel tidak dapat diuji"
			label="Simpan"
			act={refuse}
			onclose={() => (dialog = null)}
		/>
	{:else if dialog === 'return'}
		<ReasonDialog
			title="Kembalikan ke analis"
			label="Kembalikan"
			act={sendBack}
			onclose={() => (dialog = null)}
		/>
	{:else if dialog === 'unpay'}
		<ReasonDialog
			title="Batalkan pembayaran"
			label="Batalkan pembayaran"
			act={unpay}
			onclose={() => (dialog = null)}
		/>
	{:else if dialog === 'release'}
		<Dialog
			open
			title="Validasi dan terbitkan"
			description="Setelah terbit, hasilnya tidak bisa diubah lagi."
			error={failure}
			onclose={() => (dialog = null)}
		>
			<form class="grid gap-4" onsubmit={release}>
				<Field label="Kesimpulan (opsional)" id="conclusion">
					<Textarea id="conclusion" rows={3} maxlength={1000} bind:value={conclusion} />
				</Field>
				<FormActions label="Terbitkan" loading={busy} oncancel={() => (dialog = null)} />
			</form>
		</Dialog>
	{:else if dialog === 'pay'}
		<Dialog
			open
			title="Terima pembayaran"
			description={`${s.customer}, ${formatRupiah(s.total)}.`}
			error={failure}
			onclose={() => (dialog = null)}
		>
			<form class="grid gap-4 sm:grid-cols-2" onsubmit={takePayment}>
				<PayFields bind:pay id="pay" />
				<div class="sm:col-span-2">
					<FormActions label="Simpan pembayaran" loading={busy} oncancel={() => (dialog = null)} />
				</div>
			</form>
		</Dialog>
	{/if}
{/if}
