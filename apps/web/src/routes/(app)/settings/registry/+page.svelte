<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Settings > Registry and statistics: opt-in per facility. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { telemetryForm } from '@rosela/forms';
	import { errorText, formatDateTime, t } from '@rosela/i18n';
	import { Alert, Badge, Button, Card, Checkbox, Dialog, Field, Input } from '@rosela/ui';
	import { onMount } from 'svelte';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import { validate } from '#lib/forms.js';
	import { session } from '#lib/session.svelte.js';

	const facility_id = session.facilityId!;
	let view = $state<Schemas['TelemetrySettingsView'] | null>(null);
	let form = $state({
		update_check: false,
		register_facility: false,
		public_listing: false,
		basic_stats: false,
		contact_email: ''
	});
	let preview = $state<Schemas['TelemetryPreview'] | null>(null);
	let failure = $state<string | null>(null);
	let saved = $state(false);
	let busy = $state(false);
	let editing = $state(false);
	function start() {
		if (!view) return;
		form = { ...view, contact_email: view.contact_email ?? '' };
		failure = null;
		saved = false;
		editing = true;
	}

	async function load() {
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/telemetry', {
			params: { path: { facility_id } }
		});
		if (!data) {
			failure = errorText(error);
			return;
		}
		view = data;
		form = { ...data, contact_email: data.contact_email ?? '' };
	}
	onMount(load);

	async function save(e: SubmitEvent) {
		e.preventDefault();
		failure = null;
		saved = false;
		const v = validate(telemetryForm, form);
		if (v.errors) {
			failure = Object.values(v.errors)[0] ?? t('common.internal');
			return;
		}
		busy = true;
		const { data, error } = await api.PUT('/api/v1/facilities/{facility_id}/telemetry', {
			params: { path: { facility_id } },
			body: { ...form, contact_email: form.contact_email.trim() || null }
		});
		busy = false;
		if (!data) failure = errorText(error);
		else {
			view = data;
			editing = false;
			saved = true;
			preview = null;
		}
	}

	async function showPreview() {
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/telemetry/preview', {
			params: { path: { facility_id } }
		});
		if (data) preview = data;
		else failure = errorText(error);
	}

	const options = [
		{
			key: 'update_check',
			title: 'Cek pembaruan',
			text: 'Versi Rosela, sistem operasi dan ID instalasi acak, sekali sehari.'
		},
		{
			key: 'register_facility',
			title: 'Daftarkan fasyankes',
			text: 'Nama, jenis, kabupaten/kota, provinsi, dan email kontak bila diisi.'
		},
		{
			key: 'public_listing',
			title: 'Tampilkan di daftar pengguna publik',
			text: 'Nama dan kota fasyankes di situs proyek. Perlu pendaftaran fasyankes.'
		},
		{
			key: 'basic_stats',
			title: 'Statistik dasar',
			text: 'Versi, modul aktif, jumlah fasyankes dan rentang jumlah pengguna, kunjungan, tempat tidur, sekali sebulan.'
		}
	] as const;
</script>

<h1 class="text-2xl font-extrabold">{t('nav.registry')}</h1>

{#if view?.kill_switch_active}
	<Alert>
		Server memakai ROSELA_TELEMETRY=off. Apa pun pilihannya, tidak ada data yang dikirim.
	</Alert>
{/if}

<Card
	title="Pilihan untuk {session.facility?.facility.name}"
	description="Semua pilihan mati sampai dicentang. Data pasien, NIK, nama pegawai, diagnosis, resep, tagihan, alamat IP dan isi log audit tidak pernah dikirim. Cek pembaruan dikirim sehari sekali, pendaftaran saat berubah atau seminggu sekali, statistik sebulan sekali."
>
	<div class="grid gap-4">
		{#if view}
			<ul class="divide-y rounded-md border">
				{#each options as o (o.key)}
					<li class="flex items-start justify-between gap-3 p-3">
						<span class="grid gap-1">
							<span class="font-medium">{o.title}</span>
							<span class="text-sm text-muted-foreground">{o.text}</span>
						</span>
						<Badge tone={view[o.key] ? 'success' : 'neutral'}>
							{view[o.key] ? 'Aktif' : 'Mati'}
						</Badge>
					</li>
				{/each}
			</ul>
			{#if view.contact_email}<p class="text-sm">Email kontak: {view.contact_email}</p>{/if}
		{/if}
		<FormError message={editing ? null : failure} />
		{#if saved}<Alert tone="success">Pilihan tersimpan dan tercatat di log audit.</Alert>{/if}
		<div class="flex flex-wrap items-center gap-2">
			<Button onclick={start} disabled={!view}>Ubah pilihan</Button>
			<Button variant="outline" onclick={showPreview}>{t('action.preview')}</Button>
			{#if view?.updated_at}<span class="text-sm text-muted-foreground">
					Terakhir diubah {formatDateTime(view.updated_at)}
				</span>{/if}
		</div>
	</div>
	{#if preview}
		<pre class="mt-4 max-h-96 overflow-auto rounded-md bg-muted p-3 text-xs">{JSON.stringify(
				preview,
				null,
				2
			)}</pre>
	{/if}
</Card>

<Dialog
	bind:open={editing}
	title="Pilihan untuk {session.facility?.facility.name}"
	size="lg"
	error={failure}
	onclose={() => (failure = null)}
>
	<form class="grid gap-4" onsubmit={save}>
		{#each options as o (o.key)}
			<label
				class="flex gap-3 rounded-md border p-3 {o.key === 'public_listing' &&
				!form.register_facility
					? 'opacity-50'
					: ''}"
			>
				<Checkbox
					class="mt-0.5"
					bind:checked={form[o.key]}
					disabled={o.key === 'public_listing' && !form.register_facility}
				/>
				<span class="grid gap-1">
					<span class="font-medium">{o.title}</span><span class="text-sm text-muted-foreground">
						{o.text}
					</span>
				</span>
			</label>
		{/each}
		{#if form.register_facility}
			<Field label="Email kontak admin (opsional)" id="contact_email">
				<Input id="contact_email" type="email" bind:value={form.contact_email} />
			</Field>
		{/if}
		<FormActions loading={busy} oncancel={() => (editing = false)} />
	</form>
</Dialog>
