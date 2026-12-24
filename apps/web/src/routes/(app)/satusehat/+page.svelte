<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- SATUSEHAT for this facility: the connection, the Location of each
     polyclinic, and what was sent for today's visits. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatDateTime, t } from '@rosela/i18n';
	import { Badge, Button, Card, Checkbox, Field, Input, Select } from '@rosela/ui';
	import { onMount } from 'svelte';
	import { api } from '#lib/api.js';
	import FormError from '#lib/components/form-error.svelte';
	import { formatTime } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';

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
		client_secret: ''
	});
	let locations = $state<Record<string, string>>({});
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
		form = {
			enabled: data.enabled,
			environment: data.environment ?? 'development',
			auth_url: data.auth_url,
			base_url: data.base_url,
			organization_id: data.organization_id,
			client_id: data.client_id,
			client_secret: ''
		};
		locations = Object.fromEntries(data.locations.map((l) => [l.unit_id, l.location_id ?? '']));
	}

	async function loadItems() {
		const { data } = await api.GET('/api/v1/facilities/{facility_id}/satusehat/submissions', {
			params: { path: { facility_id } }
		});
		items = data?.items ?? [];
	}

	onMount(() => {
		void loadSettings();
		void loadItems();
		const timer = setInterval(loadItems, 30_000);
		return () => clearInterval(timer);
	});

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

	async function saveLocation(unit_id: string) {
		failure = null;
		busy = `loc:${unit_id}`;
		const { error } = await api.PUT(
			'/api/v1/facilities/{facility_id}/satusehat/locations/{unit_id}',
			{
				params: { path: { facility_id, unit_id } },
				body: { location_id: locations[unit_id]?.trim() || undefined }
			}
		);
		busy = null;
		if (error) failure = errorText(error);
		else notice = 'ID Location tersimpan.';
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
			tanda vital, tindakan dan resep obat yang punya kode KFA.
		</p>
	</div>
	{#if settings?.configured}
		<Badge tone={settings.enabled ? 'success' : 'neutral'}>
			{settings.enabled ? 'Aktif' : 'Nonaktif'}
		</Badge>
	{/if}
</div>

<FormError message={failure} />
{#if notice}<p class="text-sm text-muted-foreground" role="status">{notice}</p>{/if}

{#if settings}
	<Card
		title="Koneksi"
		description="Alamat, Organization ID, client ID dan client secret didapat dari pendaftaran fasyankes di SATUSEHAT. Client secret disimpan terenkripsi dan tidak pernah ditampilkan."
	>
		<form class="grid gap-4" onsubmit={save}>
			<label class="flex items-center gap-2 text-sm">
				<Checkbox bind:checked={form.enabled} disabled={!canManage} />
				Kirim kunjungan yang selesai ke SATUSEHAT
			</label>
			<div class="grid gap-4 sm:grid-cols-2">
				<Field label="Lingkungan" id="environment">
					<Select id="environment" bind:value={form.environment} disabled={!canManage}>
						{#each ['development', 'staging', 'production'] as env (env)}
							<option value={env}>{t(`satusehat.environment.${env}`)}</option>
						{/each}
					</Select>
				</Field>
				<Field label="Organization ID" id="organization_id">
					<Input id="organization_id" bind:value={form.organization_id} disabled={!canManage} />
				</Field>
				<Field label="Alamat autentikasi" id="auth_url">
					<Input
						id="auth_url"
						bind:value={form.auth_url}
						placeholder="https://…/oauth2/v1"
						disabled={!canManage}
					/>
				</Field>
				<Field label="Alamat FHIR" id="base_url">
					<Input
						id="base_url"
						bind:value={form.base_url}
						placeholder="https://…/fhir-r4/v1"
						disabled={!canManage}
					/>
				</Field>
				<Field label="Client ID" id="client_id">
					<Input id="client_id" bind:value={form.client_id} disabled={!canManage} />
				</Field>
				<Field label="Client secret" id="client_secret">
					<Input
						id="client_secret"
						type="password"
						autocomplete="new-password"
						bind:value={form.client_secret}
						placeholder={settings.has_secret ? 'Tersimpan. Kosongkan bila tidak diganti.' : ''}
						disabled={!canManage}
					/>
				</Field>
			</div>
			{#if canManage}
				<div class="flex flex-wrap gap-2">
					<Button type="submit" loading={busy === 'save'}>{t('action.save')}</Button>
					{#if settings.configured}
						<Button variant="outline" loading={busy === 'check'} onclick={check}>
							Uji koneksi
						</Button>
					{/if}
				</div>
			{/if}
			{#if settings.updated_at}
				<p class="text-xs text-muted-foreground">
					Terakhir diubah {formatDateTime(settings.updated_at)}
				</p>
			{/if}
		</form>
	</Card>

	<Card
		title="Location tiap poli dan IGD"
		description="ID Location dibuat saat poli atau IGD didaftarkan di SATUSEHAT. Kunjungan tanpa ID Location belum bisa dikirim."
	>
		<div class="grid gap-3">
			{#each settings.locations as l (l.unit_id)}
				<div class="grid gap-2 sm:grid-cols-[14rem_1fr_auto] sm:items-end">
					<p class="font-medium">{l.unit_name}</p>
					<Field label="ID Location" id="loc_{l.unit_id}">
						<Input id="loc_{l.unit_id}" bind:value={locations[l.unit_id]} disabled={!canManage} />
					</Field>
					{#if canManage}
						<Button
							variant="outline"
							loading={busy === `loc:${l.unit_id}`}
							onclick={() => saveLocation(l.unit_id)}
						>
							{t('action.save')}
						</Button>
					{/if}
				</div>
			{:else}
				<p class="text-sm text-muted-foreground">Belum ada poli rawat jalan atau IGD.</p>
			{/each}
		</div>
	</Card>
{/if}

<Card title="Pengiriman hari ini">
	<p class="mb-3 text-sm text-muted-foreground">
		{counts.sent} terkirim · {counts.queued} menunggu · {counts.failed} gagal
	</p>
	<div class="overflow-x-auto">
		<table class="w-full text-left text-sm">
			<thead class="border-b text-muted-foreground">
				<tr>
					<th class="px-2 py-2 font-medium">Antrean</th>
					<th class="px-2 py-2 font-medium">Pasien</th>
					<th class="px-2 py-2 font-medium">Status</th>
					<th class="px-2 py-2 font-medium">Keterangan</th>
					<th class="px-2 py-2"></th>
				</tr>
			</thead>
			<tbody class="divide-y">
				{#each items as i (i.visit_id)}
					<tr class="align-top">
						<td class="px-2 py-2 font-mono">{i.queue_code}</td>
						<td class="px-2 py-2">
							<span class="font-medium">{i.patient_name}</span>
							<span class="block text-xs text-muted-foreground">{i.mrn} · {i.unit_name}</span>
						</td>
						<td class="px-2 py-2">
							<Badge tone={tone(i.status)}>{t(`submission.status.${i.status}`)}</Badge>
							<span class="block text-xs text-muted-foreground">
								{i.sent_at ? formatTime(i.sent_at) : `${i.attempts} kali dicoba`}
							</span>
						</td>
						<td class="max-w-md px-2 py-2">
							{#if i.problem}<p>{t(`submission.problem.${i.problem}`)}</p>{/if}
							{#if i.detail}<p class="text-xs break-words text-muted-foreground">{i.detail}</p>{/if}
							{#if i.encounter_id}<p class="font-mono text-xs">Encounter {i.encounter_id}</p>{/if}
						</td>
						<td class="px-2 py-2 text-right">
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
						</td>
					</tr>
				{:else}
					<tr>
						<td colspan="5" class="px-2 py-4 text-center text-muted-foreground">
							Belum ada kunjungan yang dikirim hari ini.
						</td>
					</tr>
				{/each}
			</tbody>
		</table>
	</div>
</Card>
