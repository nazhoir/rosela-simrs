<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Donors: who they are, how often they gave, and who may not give now. -->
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
		Table
	} from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import { given } from '#lib/forms.js';
	import { formatDate, today } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';
	import { groupText } from './blood.js';
	import DonationDialog from './donation-dialog.svelte';
	import GroupFields from './group-fields.svelte';

	type Donor = Schemas['Donor'];
	const facility_id = session.facilityId!;
	const blank = {
		full_name: '',
		nik: '',
		sex: 'male' as Schemas['Sex'],
		birth_date: '',
		blood_group: '' as Schemas['BloodGroup'] | '',
		rhesus: 'positive' as Schemas['Rhesus'],
		phone: '',
		address: ''
	};
	let q = $state('');
	let deferred = $state(false);
	let rows = $state<Donor[]>([]);
	let editing = $state<Donor | 'new' | null>(null);
	let form = $state({ ...blank });
	let deferring = $state<Donor | null>(null);
	let deferral = $state({ reason: '', until: '' });
	let giving = $state<Donor | null>(null);
	let failure = $state<string | null>(null);
	let busy = $state(false);

	async function load() {
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/blood/donors', {
			params: { path: { facility_id }, query: { q: given(q), deferred } }
		});
		rows = data?.items ?? [];
		failure = data ? null : errorText(error);
	}
	$effect(() => {
		void load();
	});

	function edit(d: Donor | null) {
		editing = d ?? 'new';
		form = d
			? {
					full_name: d.full_name,
					nik: d.nik ?? '',
					sex: d.sex,
					birth_date: d.birth_date,
					blood_group: d.blood_group,
					rhesus: d.rhesus,
					phone: d.phone ?? '',
					address: d.address ?? ''
				}
			: { ...blank };
		failure = null;
	}

	/** Shows an error in the open dialog, or closes it and reads the list again. */
	async function finish(error: unknown) {
		busy = false;
		failure = error ? errorText(error) : null;
		if (failure) return;
		editing = null;
		deferring = null;
		await load();
	}

	async function save(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const body = {
			...form,
			blood_group: form.blood_group as Schemas['BloodGroup'],
			nik: given(form.nik),
			phone: given(form.phone),
			address: given(form.address)
		};
		const { error } =
			editing && editing !== 'new'
				? await api.PUT('/api/v1/facilities/{facility_id}/blood/donors/{donor_id}', {
						params: { path: { facility_id, donor_id: editing.id } },
						body
					})
				: await api.POST('/api/v1/facilities/{facility_id}/blood/donors', {
						params: { path: { facility_id } },
						body
					});
		await finish(error);
	}

	async function defer(d: Donor, reason?: string, until?: string) {
		busy = true;
		const { error } = await api.POST(
			'/api/v1/facilities/{facility_id}/blood/donors/{donor_id}/deferral',
			{ params: { path: { facility_id, donor_id: d.id } }, body: { reason, until } }
		);
		await finish(error);
	}

	function startDeferral(d: Donor) {
		deferring = d;
		deferral = { reason: '', until: '' };
		failure = null;
	}
</script>

{#if !editing && !deferring}<FormError message={failure} />{/if}
<Card>
	<form
		class="mb-3 flex flex-wrap items-end gap-3"
		onsubmit={(e) => {
			e.preventDefault();
			void load();
		}}
	>
		<Field label="Nama, nomor, NIK atau HP" id="q"><Input id="q" bind:value={q} /></Field>
		<label class="flex items-center gap-2 pb-2 text-sm">
			<Checkbox bind:checked={deferred} /> Hanya yang ditangguhkan
		</label>
		<Button type="submit" variant="outline">Cari</Button>
		<Button class="ml-auto" onclick={() => edit(null)}>Tambah pendonor</Button>
	</form>
	<DataTable
		columns={['Pendonor', 'Golongan', 'Kontak', 'Donasi', 'Terakhir', '']}
		{rows}
		empty="Belum ada pendonor."
	>
		{#snippet row(d)}
			<Table.Cell class="px-3 py-2">
				<p class="font-medium">{d.full_name}</p>
				<p class="text-xs text-muted-foreground">
					{d.number} · {t(`sex.${d.sex}`)} · {formatDate(d.birth_date)}
				</p>
				{#if d.deferred}
					<Badge tone="danger">
						Ditangguhkan{d.deferred_until ? ` sampai ${formatDate(d.deferred_until)}` : ''}
					</Badge>
					<p class="text-xs text-muted-foreground">{d.defer_reason}</p>
				{/if}
			</Table.Cell>
			<Table.Cell class="px-3 py-2 font-semibold">{groupText(d)}</Table.Cell>
			<Table.Cell class="px-3 py-2">{d.phone ?? '-'}</Table.Cell>
			<Table.Cell class="px-3 py-2 tabular-nums">{d.donations} kali</Table.Cell>
			<Table.Cell class="px-3 py-2">
				{d.last_donation ? formatDate(d.last_donation) : '-'}
			</Table.Cell>
			<Table.Cell class="px-3 py-2">
				<div class="flex flex-wrap justify-end gap-1">
					{#if d.deferred}
						<Button size="sm" variant="outline" onclick={() => defer(d)}>Boleh donor lagi</Button>
					{:else}
						<Button size="sm" onclick={() => (giving = d)}>Donasi</Button>
						<Button size="sm" variant="ghost" onclick={() => startDeferral(d)}>Tangguhkan</Button>
					{/if}
					<Button size="sm" variant="ghost" onclick={() => edit(d)}>Ubah</Button>
				</div>
			</Table.Cell>
		{/snippet}
	</DataTable>
</Card>

{#if editing}
	<Dialog
		open
		title={editing === 'new' ? 'Tambah pendonor' : 'Ubah pendonor'}
		error={failure}
		onclose={() => (editing = null)}
	>
		<form class="grid gap-4 sm:grid-cols-2" onsubmit={save}>
			<Field label="Nama lengkap" id="full_name">
				<Input id="full_name" required maxlength={200} bind:value={form.full_name} />
			</Field>
			<Field label="NIK (opsional)" id="nik">
				<Input id="nik" inputmode="numeric" maxlength={16} bind:value={form.nik} />
			</Field>
			<Field label="Jenis kelamin" id="sex">
				<Select id="sex" bind:value={form.sex}>
					<option value="male">{t('sex.male')}</option>
					<option value="female">{t('sex.female')}</option>
				</Select>
			</Field>
			<Field label="Tanggal lahir" id="birth_date">
				<Input id="birth_date" type="date" required max={today()} bind:value={form.birth_date} />
			</Field>
			<GroupFields bind:form />
			<Field label="Nomor HP (opsional)" id="phone">
				<Input id="phone" inputmode="tel" maxlength={30} bind:value={form.phone} />
			</Field>
			<Field label="Alamat (opsional)" id="address">
				<Input id="address" maxlength={300} bind:value={form.address} />
			</Field>
			<div class="sm:col-span-2">
				<FormActions label="Simpan" loading={busy} oncancel={() => (editing = null)} />
			</div>
		</form>
	</Dialog>
{/if}

{#if deferring}
	<Dialog
		open
		title="Tangguhkan pendonor"
		description={`${deferring.full_name} tidak bisa donor selama ditangguhkan.`}
		error={failure}
		onclose={() => (deferring = null)}
	>
		<form
			class="grid gap-4"
			onsubmit={(e) => {
				e.preventDefault();
				void defer(deferring!, deferral.reason, deferral.until || undefined);
			}}
		>
			<Field label="Alasan" id="reason">
				<Input id="reason" required maxlength={300} bind:value={deferral.reason} />
			</Field>
			<Field label="Sampai tanggal" id="until" hint="Kosongkan bila sampai dibuka petugas.">
				<Input id="until" type="date" min={today()} bind:value={deferral.until} />
			</Field>
			<FormActions
				label="Tangguhkan"
				loading={busy}
				disabled={!deferral.reason.trim()}
				oncancel={() => (deferring = null)}
			/>
		</form>
	</Dialog>
{/if}

{#if giving}
	<DonationDialog donor={giving} onclose={() => (giving = null)} saved={load} />
{/if}
