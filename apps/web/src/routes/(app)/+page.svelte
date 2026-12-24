<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { t } from '@rosela/i18n';
	import type { Schemas } from '@rosela/api-client';
	import { Alert, Badge, Card } from '@rosela/ui';
	import { onMount } from 'svelte';
	import { api } from '#lib/api.js';
	import FacilityTimeZone from '#lib/components/facility-time-zone.svelte';
	import { session } from '#lib/session.svelte.js';

	const f = $derived(session.facility?.facility);
	let release = $state<Schemas['ReleaseInfo'] | null>(null);

	onMount(async () => {
		if (!session.can('telemetry.setting.manage')) return;
		const { data } = await api.GET('/api/v1/telemetry/release');
		release = data ?? null;
	});
</script>

<div class="space-y-1">
	<h1 class="text-2xl font-extrabold">Selamat datang, {session.me?.display_name}</h1>
	<p class="text-muted-foreground">
		Rosela-SIMRS fase 1: rawat jalan pasien umum, dari pendaftaran sampai kasir.
	</p>
</div>

{#if release?.newer}
	<Alert>
		Rosela-SIMRS {release.latest_version} sudah tersedia (terpasang {release.current_version}){release.security
			? ', berisi perbaikan keamanan'
			: ''}.
		{#if release.release_url}
			<button
				type="button"
				class="font-medium text-primary underline"
				onclick={() => window.open(release!.release_url!, '_blank', 'noopener,noreferrer')}
			>
				Lihat catatan rilis
			</button>
		{/if}
	</Alert>
{/if}

{#if session.me && !session.me.mfa_enabled}
	<Alert>
		Verifikasi dua langkah belum aktif untuk akun Anda. Aktifkan di
		<a class="font-medium text-primary underline" href={resolve('/(app)/settings/security')}>
			Keamanan akun
		</a>.
	</Alert>
{/if}

{#if f}
	<Card title={f.name} description="Fasyankes aktif">
		<dl class="grid gap-3 text-sm sm:grid-cols-4">
			<div>
				<dt class="text-muted-foreground">Kode</dt>
				<dd class="font-medium">{f.code}</dd>
			</div>
			<div>
				<dt class="text-muted-foreground">Jenis</dt>
				<dd><Badge tone="primary">{t(`facility.kind.${f.kind}`)}</Badge></dd>
			</div>
			<div>
				<dt class="text-muted-foreground">Wilayah</dt>
				<dd>{[f.regency, f.province].filter(Boolean).join(', ') || '-'}</dd>
			</div>
			<div>
				<dt class="text-muted-foreground">Zona waktu</dt>
				<dd><FacilityTimeZone facility={f} /></dd>
			</div>
		</dl>
	</Card>
{/if}

<Card title="Yang tersedia di fase 1">
	<ul class="list-inside list-disc space-y-1 text-sm text-muted-foreground">
		<li>Pendaftaran pasien umum, nomor rekam medis, jadwal praktik dan antrean poli</li>
		<li>Kiosk anjungan mandiri dan layar panggil antrean</li>
		<li>Pemeriksaan: CPPT/SOAP, diagnosis ICD-10, tindakan ICD-9-CM, alergi dan resep</li>
		<li>Farmasi rawat jalan dan kasir (tunai dan kartu lewat EDC)</li>
		<li>Pengiriman kunjungan ke SATUSEHAT</li>
		<li>Log audit berantai, peran dan izin per fasyankes, verifikasi dua langkah</li>
	</ul>
</Card>
