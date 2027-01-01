<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- SATUSEHAT for this facility: the connection, the Location of each
     polyclinic, and what was sent for today's visits. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatDateTime, t } from '@rosela/i18n';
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
	import { onMount } from 'svelte';
	import { api } from '#lib/api.js';
	import { poll } from '#lib/browser.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import Facts from '#lib/components/facts.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import { formatTime } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';
	import FollowUps from './follow-ups.svelte';
	import Terms from './terms.svelte';

	const facility_id = session.facilityId!;
	const canManage = session.can('integration.satusehat.manage');

	let settings = $state<Schemas['SatusehatSettings'] | null>(null);
	let form = $state({
		enabled: false,
		environment: 'development' as Schemas['SatusehatEnvironment'],
		auth_url: '',
		base_url: '',
		organization_id: '',
		client_id: '',
		client_secret: '',
		extended: false
	});
	let editing = $state(false);
	/** The unit whose Location is being changed. */
	let location = $state<{ unit_id: string; unit_name: string; id: string } | null>(null);
	let items = $state<Schemas['Submission'][]>([]);
	let failure = $state<string | null>(null);
	let notice = $state<string | null>(null);
	let busy = $state<string | null>(null);

	async function loadSettings() {
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/satusehat/settings', {
			params: { path: { facility_id } }
		});
		if (!data) {
			failure = errorText(error);
			return;
		}
		settings = data;
	}

	async function loadItems() {
		const { data } = await api.GET('/api/v1/facilities/{facility_id}/satusehat/submissions', {
			params: { path: { facility_id } }
		});
		items = data?.items ?? [];
	}

	onMount(() => {
		void loadSettings();
		return poll(loadItems);
	});

	function start() {
		if (!settings) return;
		failure = null;
		notice = null;
		form = {
			enabled: settings.enabled,
			environment: settings.environment ?? 'development',
			auth_url: settings.auth_url,
			base_url: settings.base_url,
			organization_id: settings.organization_id,
			client_id: settings.client_id,
			client_secret: '',
			extended: settings.extended
		};
		editing = true;
	}

	async function save(e: SubmitEvent) {
		e.preventDefault();
		failure = null;
		notice = null;
		busy = 'save';
		const { data, error } = await api.PUT('/api/v1/facilities/{facility_id}/satusehat/settings', {
			params: { path: { facility_id } },
			body: { ...form, client_secret: form.client_secret.trim() || undefined }
		});
		busy = null;
		if (!data) {
			failure = errorText(error);
			return;
		}
		editing = false;
		notice = 'Pengaturan tersimpan.';
		await loadSettings();
	}

	async function check() {
		failure = null;
		notice = null;
		busy = 'check';
		const { data, error } = await api.POST('/api/v1/facilities/{facility_id}/satusehat/check', {
			params: { path: { facility_id } }
		});
		busy = null;
		if (!data) failure = errorText(error);
		else if (data.ok) notice = 'Terhubung: SATUSEHAT memberi token akses.';
		else failure = data.problem ? t(`submission.problem.${data.problem}`) : (data.detail ?? '');
	}

	async function saveLocation(e: SubmitEvent) {
		e.preventDefault();
		if (!location) return;
		failure = null;
		busy = 'location';
		const { error } = await api.PUT(
			'/api/v1/facilities/{facility_id}/satusehat/locations/{unit_id}',
			{
				params: { path: { facility_id, unit_id: location.unit_id } },
				body: { location_id: location.id.trim() || undefined }
			}
		);
		busy = null;
		if (error) failure = errorText(error);
		else {
			location = null;
			notice = 'ID Location tersimpan.';
			await loadSettings();
		}
	}

	async function resend(visit_id: string) {
		failure = null;
		busy = `send:${visit_id}`;
		const { error } = await api.POST(
			'/api/v1/facilities/{facility_id}/satusehat/submissions/{visit_id}/resend',
			{ params: { path: { facility_id, visit_id } } }
		);
		busy = null;
		if (error) failure = errorText(error);
		await loadItems();
	}

	function tone(status: string) {
		if (status === 'sent') return 'success' as const;
		if (status === 'failed') return 'danger' as const;
		return 'neutral' as const;
	}

	const counts = $derived({
		sent: items.filter((i) => i.status === 'sent').length,
		failed: items.filter((i) => i.status === 'failed').length,
		queued: items.filter((i) => i.status === 'queued').length
	});
</script>

<div class="flex flex-wrap items-end justify-between gap-3">
	<div>
		<h1 class="text-2xl font-extrabold">SATUSEHAT</h1>
		<p class="text-sm text-muted-foreground">
			Kunjungan rawat jalan dikirim otomatis setelah pemeriksaan selesai: Encounter, diagnosis,
			tanda vital, tindakan dan resep obat yang punya kode KFA. Hasil penunjang dan data lanjutan
			menyusul setelah kunjungannya terkirim.
		</p>
	</div>
</div>

<FormError message={editing || location ? null : failure} />
{#if notice}<p class="text-sm text-muted-foreground" role="status">{notice}</p>{/if}

{#if settings}
	<Card
		title="Koneksi"
		description="Alamat, Organization ID, client ID dan client secret didapat dari pendaftaran fasyankes di SATUSEHAT. Client secret disimpan terenkripsi dan tidak pernah ditampilkan."
	>
		{#snippet actions()}
			<div class="flex flex-wrap items-center gap-2">
				<Badge tone={settings?.enabled ? 'success' : 'neutral'}>
					{settings?.enabled ? 'Aktif' : 'Nonaktif'}
				</Badge>
				{#if canManage}
					{#if settings?.configured}
						<Button size="sm" variant="outline" loading={busy === 'check'} onclick={check}>
							Uji koneksi
						</Button>
					{/if}
					<Button size="sm" variant="outline" onclick={start}>Ubah pengaturan</Button>
				{/if}
			</div>
		{/snippet}
		<Facts
			items={[
				[
					'Lingkungan',
					settings.environment ? t(`satusehat.environment.${settings.environment}`) : null
				],
				['Organization ID', settings.organization_id],
				['Alamat autentikasi', settings.auth_url],
				['Alamat FHIR', settings.base_url],
				['Client ID', settings.client_id],
				['Client secret', settings.has_secret ? 'Tersimpan' : null],
				['Data lanjutan', settings.extended ? 'Ikut dikirim' : 'Tidak dikirim']
			]}
		/>
		{#if settings.updated_at}
			<p class="mt-3 text-xs text-muted-foreground">
				Terakhir diubah {formatDateTime(settings.updated_at)}
			</p>
		{/if}
	</Card>

	<Card
		title="Location tiap poli dan IGD"
		description="ID Location dibuat saat poli atau IGD didaftarkan di SATUSEHAT. Kunjungan tanpa ID Location belum bisa dikirim."
	>
		<DataTable
			columns={['Unit', 'ID Location', '']}
			rows={settings.locations}
			empty="Belum ada poli rawat jalan atau IGD."
		>
			{#snippet row(l)}
				<Table.Cell class="px-3 py-2 font-medium">{l.unit_name}</Table.Cell>
				<Table.Cell
					class="px-3 py-2 {l.location_id ? 'font-mono text-xs' : 'text-muted-foreground'}"
				>
					{l.location_id ?? 'Belum diisi'}
				</Table.Cell>
				<Table.Cell class="px-3 py-2 text-right">
					{#if canManage}
						<Button
							size="sm"
							variant="ghost"
							onclick={() => {
								failure = null;
								notice = null;
								location = { unit_id: l.unit_id, unit_name: l.unit_name, id: l.location_id ?? '' };
							}}
						>
							Ubah
						</Button>
					{/if}
				</Table.Cell>
			{/snippet}
		</DataTable>
	</Card>
{/if}

<Card title="Pengiriman hari ini">
	<p class="mb-3 text-sm text-muted-foreground">
		{counts.sent} terkirim · {counts.queued} menunggu · {counts.failed} gagal
	</p>
	<div class="overflow-x-auto">
		<Table.Root class="w-full text-left text-sm">
			<Table.Header class="border-b text-muted-foreground">
				<Table.Row>
					<Table.Head class="px-2 py-2 font-medium">Antrean</Table.Head>
					<Table.Head class="px-2 py-2 font-medium">Pasien</Table.Head>
					<Table.Head class="px-2 py-2 font-medium">Status</Table.Head>
					<Table.Head class="px-2 py-2 font-medium">Keterangan</Table.Head>
					<Table.Head class="px-2 py-2"></Table.Head>
				</Table.Row>
			</Table.Header>
			<Table.Body class="divide-y">
				{#each items as i (i.visit_id)}
					<Table.Row class="align-top">
						<Table.Cell class="px-2 py-2 font-mono">{i.queue_code}</Table.Cell>
						<Table.Cell class="px-2 py-2">
							<span class="font-medium">{i.patient_name}</span>
							<span class="block text-xs text-muted-foreground">{i.mrn} · {i.unit_name}</span>
						</Table.Cell>
						<Table.Cell class="px-2 py-2">
							<Badge tone={tone(i.status)}>{t(`submission.status.${i.status}`)}</Badge>
							<span class="block text-xs text-muted-foreground">
								{i.sent_at ? formatTime(i.sent_at) : `${i.attempts} kali dicoba`}
							</span>
						</Table.Cell>
						<Table.Cell class="max-w-md px-2 py-2">
							{#if i.problem}<p>{t(`submission.problem.${i.problem}`)}</p>{/if}
							{#if i.detail}<p class="text-xs break-words text-muted-foreground">{i.detail}</p>{/if}
							{#if i.encounter_id}<p class="font-mono text-xs">Encounter {i.encounter_id}</p>{/if}
						</Table.Cell>
						<Table.Cell class="px-2 py-2 text-right">
							{#if canManage && (i.status === 'failed' || i.status === 'skipped')}
								<Button
									size="sm"
									variant="outline"
									loading={busy === `send:${i.visit_id}`}
									onclick={() => resend(i.visit_id)}
								>
									Kirim ulang
								</Button>
							{/if}
						</Table.Cell>
					</Table.Row>
				{:else}
					<Table.Row>
						<Table.Cell colspan={5} class="px-2 py-4 text-center text-muted-foreground">
							Belum ada kunjungan yang dikirim hari ini.
						</Table.Cell>
					</Table.Row>
				{/each}
			</Table.Body>
		</Table.Root>
	</div>
</Card>

<FollowUps />

{#if settings?.extended}<Terms {canManage} />{/if}

<Dialog
	bind:open={editing}
	title="Koneksi SATUSEHAT"
	error={failure}
	onclose={() => (failure = null)}
>
	<form class="grid gap-4" onsubmit={save}>
		<label class="flex items-center gap-2 text-sm">
			<Checkbox bind:checked={form.enabled} />
			Kirim kunjungan yang selesai ke SATUSEHAT
		</label>
		<label class="flex items-start gap-2 text-sm">
			<Checkbox bind:checked={form.extended} disabled={!form.enabled} />
			<span>
				Kirim juga data lanjutan
				<span class="block text-muted-foreground">
					Alergi, penilaian dan prognosis, rencana, penjamin, resume medis, obat yang diserahkan,
					imunisasi dan diet. Isi catatan dokter ikut terkirim.
				</span>
			</span>
		</label>
		<div class="grid gap-4 sm:grid-cols-2">
			<Field label="Lingkungan" id="environment">
				<Select id="environment" bind:value={form.environment}>
					{#each ['development', 'staging', 'production'] as env (env)}
						<option value={env}>{t(`satusehat.environment.${env}`)}</option>
					{/each}
				</Select>
			</Field>
			<Field label="Organization ID" id="organization_id">
				<Input id="organization_id" bind:value={form.organization_id} />
			</Field>
			<Field label="Alamat autentikasi" id="auth_url">
				<Input id="auth_url" bind:value={form.auth_url} placeholder="https://…/oauth2/v1" />
			</Field>
			<Field label="Alamat FHIR" id="base_url">
				<Input id="base_url" bind:value={form.base_url} placeholder="https://…/fhir-r4/v1" />
			</Field>
			<Field label="Client ID" id="client_id">
				<Input id="client_id" bind:value={form.client_id} />
			</Field>
			<Field label="Client secret" id="client_secret">
				<Input
					id="client_secret"
					type="password"
					autocomplete="new-password"
					bind:value={form.client_secret}
					placeholder={settings?.has_secret ? 'Tersimpan. Kosongkan bila tidak diganti.' : ''}
				/>
			</Field>
		</div>
		<FormActions loading={busy === 'save'} oncancel={() => (editing = false)} />
	</form>
</Dialog>

<Dialog
	title="Location {location?.unit_name ?? ''}"
	size="sm"
	open={!!location}
	onclose={() => {
		location = null;
		failure = null;
	}}
	error={failure}
>
	{#if location}
		<form class="grid gap-4" onsubmit={saveLocation}>
			<Field label="ID Location" id="location-id" hint="Kosongkan untuk menghapus.">
				<Input id="location-id" bind:value={location.id} />
			</Field>
			<FormActions loading={busy === 'location'} oncancel={() => (location = null)} />
		</form>
	{/if}
</Dialog>
