<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { t } from '@rosela/i18n';
	import type { Schemas } from '@rosela/api-client';
	import { Alert, Badge, Button, Card } from '@rosela/ui';
	import { onMount } from 'svelte';
	import { api } from '#lib/api.js';
	import { openExternal } from '#lib/browser.js';
	import FacilityIdentity from '#lib/components/facility-identity.svelte';
	import FacilityTimeZone from '#lib/components/facility-time-zone.svelte';
	import GuideCard from '#lib/components/guide-card.svelte';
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
		Rosela-SIMRS: dari pendaftaran, pemeriksaan dan penunjang sampai kasir dan keuangan.
	</p>
</div>

{#if release?.newer}
	<Alert>
		Rosela-SIMRS {release.latest_version} sudah tersedia (terpasang {release.current_version}){release.security
			? ', berisi perbaikan keamanan'
			: ''}.
		{#if release.release_url}
			<Button
				variant="link"
				type="button"
				class="h-auto p-0 font-medium text-primary underline"
				onclick={() => openExternal(release!.release_url!)}
			>
				Lihat catatan rilis
			</Button>
		{/if}
		{#if session.can('core.system.update')}
			<a class="font-medium text-primary underline" href={resolve('/(app)/settings/update')}>
				Buka Pembaruan sistem
			</a>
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

<GuideCard />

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
			<div class="sm:col-span-2">
				<dt class="text-muted-foreground">Alamat dan kontak</dt>
				<dd>{[f.address, f.phone, f.email].filter(Boolean).join(' · ') || '-'}</dd>
			</div>
			<div>
				<dt class="text-muted-foreground">Zona waktu</dt>
				<dd><FacilityTimeZone facility={f} /></dd>
			</div>
		</dl>
		<FacilityIdentity facility={f} />
	</Card>
{/if}

<Card title="Modul yang tersedia">
	<ul class="list-inside list-disc space-y-1 text-sm text-muted-foreground">
		<li>Pendaftaran, antrean poli dan layanan, kiosk anjungan mandiri dan layar panggil</li>
		<li>Rekam medis rawat jalan, IGD, rawat inap dan kamar operasi</li>
		<li>Laboratorium, radiologi, gizi, farmasi dan gudang farmasi</li>
		<li>Kasir, klaim INA-CBG, pembayaran bank, keuangan dan SDM</li>
		<li>SATUSEHAT, BPJS VClaim, antrean online dan Aplicares</li>
		<li>Log audit berantai, peran dan izin per fasyankes, verifikasi dua langkah</li>
	</ul>
</Card>
