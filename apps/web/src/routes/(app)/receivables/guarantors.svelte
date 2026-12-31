<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Insurers and companies that pay for patients, and the text at the foot
     of invoices. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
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
		Table,
		Textarea
	} from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import { session } from '#lib/session.svelte.js';

	const facility_id = session.facilityId!;
	const params = { path: { facility_id } };
	const canManage = session.can('billing.guarantor.manage');
	const blank = {
		kind: 'insurance' as Schemas['GuarantorKind'],
		code: '',
		name: '',
		contact: '',
		phone: '',
		email: '',
		address: '',
		payment_days: '30',
		is_active: true
	};
	let guarantors = $state<Schemas['Guarantor'][]>([]);
	let editing = $state<string | null>(null);
	let form = $state({ ...blank });
	let open = $state(false);
	let note = $state('');
	let saved = $state(false);
	let failure = $state<string | null>(null);
	let busy = $state(false);

	async function load() {
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/guarantors', {
			params
		});
		guarantors = data?.items ?? [];
		failure = data ? null : errorText(error);
	}
	$effect(() => {
		void load();
		if (session.can('billing.tariff.assign'))
			api
				.GET('/api/v1/facilities/{facility_id}/invoice-settings', { params })
				.then(({ data }) => (note = data?.note ?? ''));
	});

	function edit(g?: Schemas['Guarantor']) {
		editing = g?.id ?? null;
		form = g
			? {
					kind: g.kind,
					code: g.code,
					name: g.name,
					contact: g.contact ?? '',
					phone: g.phone ?? '',
					email: g.email ?? '',
					address: g.address ?? '',
					payment_days: String(g.payment_days),
					is_active: g.is_active
				}
			: { ...blank };
		failure = null;
		open = true;
	}

	async function save(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const body = { ...form, payment_days: Number(form.payment_days), email: form.email || null };
		const { error } = editing
			? await api.PUT('/api/v1/facilities/{facility_id}/guarantors/{guarantor_id}', {
					params: { path: { facility_id, guarantor_id: editing } },
					body
				})
			: await api.POST('/api/v1/facilities/{facility_id}/guarantors', { params, body });
		busy = false;
		failure = error ? errorText(error) : null;
		if (error) return;
		open = false;
		await load();
	}

	async function saveNote(e: SubmitEvent) {
		e.preventDefault();
		saved = false;
		const { data, error } = await api.PUT('/api/v1/facilities/{facility_id}/invoice-settings', {
			params,
			body: { note: note || null }
		});
		failure = data ? null : errorText(error);
		saved = !!data;
	}
</script>

{#if !open}<FormError message={failure} />{/if}
{#if canManage}
	<div><Button onclick={() => edit()}>Tambah penjamin</Button></div>
{/if}
<Card>
	<DataTable
		columns={['Kode', 'Nama', 'Jenis', 'Kontak', 'Jangka waktu', '']}
		rows={guarantors}
		empty="Belum ada penjamin selain BPJS."
	>
		{#snippet row(g)}
			<Table.Cell class="px-3 py-2 font-mono text-xs">{g.code}</Table.Cell>
			<Table.Cell class="px-3 py-2">
				<span class="font-semibold">{g.name}</span>
				{#if !g.is_active}<Badge>Tidak aktif</Badge>{/if}
			</Table.Cell>
			<Table.Cell class="px-3 py-2">{t(`guarantor.kind.${g.kind}`)}</Table.Cell>
			<Table.Cell class="px-3 py-2">
				{[g.contact, g.phone, g.email].filter(Boolean).join(' · ') || '-'}
			</Table.Cell>
			<Table.Cell class="px-3 py-2">{g.payment_days} hari</Table.Cell>
			<Table.Cell class="px-3 py-2 text-right">
				{#if canManage}
					<Button size="sm" variant="outline" onclick={() => edit(g)}>{t('action.edit')}</Button>
				{/if}
			</Table.Cell>
		{/snippet}
	</DataTable>
</Card>
{#if session.can('billing.tariff.assign')}
	<Card
		title="Catatan di bawah tagihan"
		description="Muncul di setiap tagihan dan kuitansi, misalnya nomor rekening fasilitas."
	>
		<form class="grid gap-3" onsubmit={saveNote}>
			<Field label="Catatan" id="note">
				<Textarea id="note" rows={3} maxlength={500} bind:value={note} />
			</Field>
			<div class="flex items-center gap-3">
				<Button type="submit" variant="outline">{t('action.save')}</Button>
				{#if saved}<p class="text-sm text-success" role="status">Tersimpan</p>{/if}
			</div>
		</form>
	</Card>
{/if}

<Dialog bind:open title={editing ? 'Ubah penjamin' : 'Tambah penjamin'} error={failure}>
	<form class="grid gap-4" onsubmit={save}>
		<div class="grid gap-4 sm:grid-cols-2">
			<Field label="Kode" id="guarantor-code">
				<Input id="guarantor-code" bind:value={form.code} required />
			</Field>
			<Field label="Nama" id="guarantor-name">
				<Input id="guarantor-name" bind:value={form.name} required />
			</Field>
			<Field label="Jenis" id="guarantor-kind">
				<Select id="guarantor-kind" bind:value={form.kind}>
					{#each ['insurance', 'company', 'government', 'other'] as k (k)}
						<option value={k}>{t(`guarantor.kind.${k}`)}</option>
					{/each}
				</Select>
			</Field>
			<Field label="Jangka waktu bayar (hari)" id="guarantor-days">
				<Input
					id="guarantor-days"
					type="number"
					min="0"
					max="365"
					bind:value={form.payment_days}
					required
				/>
			</Field>
			<Field label="Nama kontak (opsional)" id="guarantor-contact">
				<Input id="guarantor-contact" bind:value={form.contact} />
			</Field>
			<Field label="Telepon (opsional)" id="guarantor-phone">
				<Input id="guarantor-phone" bind:value={form.phone} />
			</Field>
			<Field label="Email (opsional)" id="guarantor-email">
				<Input id="guarantor-email" type="email" bind:value={form.email} />
			</Field>
		</div>
		<Field label="Alamat (opsional)" id="guarantor-address">
			<Textarea id="guarantor-address" rows={2} bind:value={form.address} />
		</Field>
		<label class="flex items-center gap-2 text-sm">
			<Checkbox bind:checked={form.is_active} />
			Masih bekerja sama
		</label>
		<FormActions loading={busy} oncancel={() => (open = false)} />
	</form>
</Dialog>
