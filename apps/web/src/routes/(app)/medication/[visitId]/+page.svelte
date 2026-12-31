<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The drugs of one visit after the handover: what the patient has left,
     each dose given, goods used without a prescription and returns. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatDateTime, formatRupiah, t } from '@rosela/i18n';
	import { Badge, Button, Card, DataTable, Dialog, Field, Input, Table } from '@rosela/ui';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import { formatDate } from '#lib/format.js';
	import { activeEmployees } from '#lib/reference.js';
	import { session } from '#lib/session.svelte.js';
	import DoseDialog from './dose-dialog.svelte';
	import ReturnDialog from './return-dialog.svelte';
	import UseDialog from './use-dialog.svelte';

	const facility_id = session.facilityId!;
	const visit_id = $derived(page.params.visitId!);
	const canWrite = session.can('emr.medication.write');
	const canReturn = session.can('pharmacy.prescription.dispense');
	let visit = $state<Schemas['Visit'] | null>(null);
	let data = $state<Schemas['VisitMedication'] | null>(null);
	let people = $state<Schemas['Employee'][]>([]);
	let failure = $state<string | null>(null);
	let busy = $state(false);

	let giving = $state<Schemas['HandedDrug'] | null>(null);
	let dialog = $state<'use' | 'return' | null>(null);
	let cancelling = $state<{ what: 'dose' | 'use'; id: string; name: string } | null>(null);
	let reason = $state('');

	$effect(() => {
		const params = { path: { facility_id, visit_id } };
		void api
			.GET('/api/v1/facilities/{facility_id}/visits/{visit_id}', { params })
			.then((r) => (visit = r.data ?? null));
		void api
			.GET('/api/v1/facilities/{facility_id}/visits/{visit_id}/medication', { params })
			.then((r) => {
				data = r.data ?? null;
				failure = r.error ? errorText(r.error) : null;
			});
	});
	$effect(() => {
		if (canWrite && session.can('core.employee.read'))
			void activeEmployees(facility_id).then((x) => (people = x));
	});

	const left = $derived(data?.drugs.filter((d) => Number(d.left) > 0) ?? []);
	const number = (v: string) => Number(v).toLocaleString('id-ID');

	function saved(next: Schemas['VisitMedication']) {
		data = next;
		giving = null;
		dialog = null;
	}

	async function cancel(e: SubmitEvent) {
		e.preventDefault();
		if (!cancelling) return;
		busy = true;
		const body = { reason };
		const { data: next, error } =
			cancelling.what === 'dose'
				? await api.POST('/api/v1/facilities/{facility_id}/doses/{dose_id}/cancel', {
						params: { path: { facility_id, dose_id: cancelling.id } },
						body
					})
				: await api.POST('/api/v1/facilities/{facility_id}/drugs-used/{use_id}/cancel', {
						params: { path: { facility_id, use_id: cancelling.id } },
						body
					});
		busy = false;
		if (!next) {
			failure = errorText(error);
			return;
		}
		failure = null;
		cancelling = null;
		data = next;
	}
	function startCancel(what: 'dose' | 'use', id: string, name: string) {
		failure = null;
		reason = '';
		cancelling = { what, id, name };
	}
</script>

<div class="flex flex-wrap items-start justify-between gap-3">
	<div>
		<h1 class="text-2xl font-extrabold">Obat pasien</h1>
		{#if visit}
			<p class="text-sm text-muted-foreground">
				<strong class="text-foreground">{visit.patient_name}</strong> · No. RM {visit.mrn} ·
				{visit.unit_name} · {formatDate(visit.visit_date)}
			</p>
		{/if}
	</div>
	<div class="flex flex-wrap gap-2 print:hidden">
		{#if canWrite && data?.can_record && data.can_bill}
			<Button onclick={() => (dialog = 'use')}>Pakai obat atau BMHP</Button>
		{/if}
		{#if canReturn && data?.can_bill && left.some((d) => d.dispense_item_id)}
			<Button variant="outline" onclick={() => (dialog = 'return')}>Retur ke farmasi</Button>
		{/if}
		{#if session.can('emr.record.read')}
			<Button
				variant="outline"
				href={resolve('/(app)/exam/[visitId]', { visitId: page.params.visitId! })}
			>
				Rekam medis
			</Button>
		{/if}
		<Button variant="outline" onclick={() => window.print()}>Cetak</Button>
	</div>
</div>

<FormError message={cancelling ? null : failure} />

{#if data}
	<Card
		title="Persediaan pasien"
		description="Obat yang sudah diserahkan farmasi, dikurangi yang diberikan dan diretur."
	>
		<DataTable
			columns={['Obat', 'Aturan pakai', 'Diserahkan', 'Diberikan', 'Diretur', 'Sisa', '']}
			rows={data.drugs}
			empty="Belum ada obat yang diserahkan untuk kunjungan ini."
		>
			{#snippet row(d)}
				<Table.Cell class="px-3 py-2">
					<span class="font-medium">{d.name}</span>
					{#if d.method}<Badge>{d.method}</Badge>{/if}
					{#if d.high_alert}<Badge tone="danger">High alert</Badge>{/if}
					{#if d.purpose !== 'treatment'}
						<Badge tone="primary">{t(`prescription.purpose.${d.purpose}`)}</Badge>
					{/if}
				</Table.Cell>
				<Table.Cell class="px-3 py-2">
					{d.dose}, {d.frequency} · {t(`route.${d.route}`)}
					{#if d.instructions}
						<span class="block text-xs text-muted-foreground">{d.instructions}</span>
					{/if}
				</Table.Cell>
				<Table.Cell class="px-3 py-2 tabular-nums">
					{number(d.quantity)}
					{d.unit}
					<span class="block text-xs text-muted-foreground">{formatDateTime(d.dispensed_at)}</span>
				</Table.Cell>
				<Table.Cell class="px-3 py-2 tabular-nums">{number(d.given)}</Table.Cell>
				<Table.Cell class="px-3 py-2 tabular-nums">{number(d.returned)}</Table.Cell>
				<Table.Cell class="px-3 py-2 font-semibold tabular-nums">{number(d.left)}</Table.Cell>
				<Table.Cell class="px-3 py-2 text-right print:hidden">
					{#if canWrite && data!.can_record && Number(d.left) > 0}
						<Button size="sm" onclick={() => (giving = d)}>Catat pemberian</Button>
					{/if}
				</Table.Cell>
			{/snippet}
		</DataTable>
	</Card>

	<Card title="Pemberian obat">
		<DataTable
			columns={['Waktu', 'Obat', 'Dosis', 'Status', 'Petugas', '']}
			rows={data.doses}
			empty="Belum ada pemberian yang dicatat."
		>
			{#snippet row(d)}
				<Table.Cell class={['px-3 py-2', d.cancelled_at && 'line-through opacity-60']}>
					{formatDateTime(d.given_at)}
				</Table.Cell>
				<Table.Cell class={['px-3 py-2', d.cancelled_at && 'line-through opacity-60']}>
					{d.drug_name}
				</Table.Cell>
				<Table.Cell class="px-3 py-2">
					{d.dose} · {t(`route.${d.route}`)}
					{#if d.note}<span class="block text-xs text-muted-foreground">{d.note}</span>{/if}
				</Table.Cell>
				<Table.Cell class="px-3 py-2">
					{#if d.cancelled_at}
						<Badge>Dibatalkan: {d.cancel_reason}</Badge>
					{:else}
						<Badge tone={d.status === 'given' ? 'success' : 'danger'}>
							{t(`dose.status.${d.status}`)}
						</Badge>
					{/if}
				</Table.Cell>
				<Table.Cell class="px-3 py-2">
					{d.recorded_by_name}
					{#if d.checked_by_name}
						<span class="block text-xs text-muted-foreground">Diperiksa {d.checked_by_name}</span>
					{/if}
				</Table.Cell>
				<Table.Cell class="px-3 py-2 text-right print:hidden">
					{#if canWrite && data!.can_record && !d.cancelled_at}
						<Button
							size="sm"
							variant="ghost"
							onclick={() => startCancel('dose', d.id, d.drug_name)}
						>
							Batalkan
						</Button>
					{/if}
				</Table.Cell>
			{/snippet}
		</DataTable>
	</Card>

	<Card
		title="Pemakaian tanpa resep"
		description="Obat dan BMHP yang dipakai langsung di unit. Mengurangi stok depo dan masuk ke tagihan."
	>
		<DataTable
			columns={['Waktu', 'Barang', 'Jumlah', 'Nilai', 'Petugas', '']}
			rows={data.used}
			empty="Tidak ada pemakaian tanpa resep."
		>
			{#snippet row(u)}
				<Table.Cell class="px-3 py-2">{formatDateTime(u.used_at)}</Table.Cell>
				<Table.Cell class={['px-3 py-2', u.cancelled_at && 'line-through opacity-60']}>
					{u.drug_name}
					{#if u.note}<span class="block text-xs text-muted-foreground">{u.note}</span>{/if}
				</Table.Cell>
				<Table.Cell class="px-3 py-2 tabular-nums">{number(u.quantity)} {u.unit}</Table.Cell>
				<Table.Cell class="px-3 py-2 tabular-nums">
					{formatRupiah((Number(u.quantity) * Number(u.unit_price)).toFixed(2))}
				</Table.Cell>
				<Table.Cell class="px-3 py-2">{u.used_by_name}</Table.Cell>
				<Table.Cell class="px-3 py-2 text-right print:hidden">
					{#if u.cancelled_at}
						<Badge>Dibatalkan: {u.cancel_reason}</Badge>
					{:else if canWrite && data!.can_bill}
						<Button size="sm" variant="ghost" onclick={() => startCancel('use', u.id, u.drug_name)}>
							Batalkan
						</Button>
					{/if}
				</Table.Cell>
			{/snippet}
		</DataTable>
	</Card>

	{#if data.returned.length > 0}
		<Card title="Retur ke farmasi">
			<DataTable
				columns={['Waktu', 'Nomor', 'Obat', 'Jumlah', 'Alasan', 'Petugas']}
				rows={data.returned}
			>
				{#snippet row(r)}
					<Table.Cell class="px-3 py-2">{formatDateTime(r.created_at)}</Table.Cell>
					<Table.Cell class="px-3 py-2 font-mono text-xs">{r.number}</Table.Cell>
					<Table.Cell class="px-3 py-2">{r.drug_name}</Table.Cell>
					<Table.Cell class="px-3 py-2 tabular-nums">{number(r.quantity)} {r.unit}</Table.Cell>
					<Table.Cell class="px-3 py-2">{r.reason}</Table.Cell>
					<Table.Cell class="px-3 py-2">{r.created_by_name}</Table.Cell>
				{/snippet}
			</DataTable>
		</Card>
	{/if}

	<DoseDialog drug={giving} {people} onclose={() => (giving = null)} onsaved={saved} />
	<UseDialog open={dialog === 'use'} onclose={() => (dialog = null)} onsaved={saved} />
	<ReturnDialog
		open={dialog === 'return'}
		drugs={left.filter((d) => d.dispense_item_id)}
		onclose={() => (dialog = null)}
		onsaved={saved}
	/>
{/if}

<Dialog
	open={!!cancelling}
	title="Batalkan catatan {cancelling?.name ?? ''}"
	description="Catatan tetap tampil sebagai dibatalkan."
	error={failure}
	onclose={() => {
		cancelling = null;
		failure = null;
	}}
>
	<form class="grid gap-4" onsubmit={cancel}>
		<Field label="Alasan" id="cancel-reason">
			<Input id="cancel-reason" bind:value={reason} required />
		</Field>
		<FormActions label="Batalkan catatan" loading={busy} oncancel={() => (cancelling = null)} />
	</form>
</Dialog>
