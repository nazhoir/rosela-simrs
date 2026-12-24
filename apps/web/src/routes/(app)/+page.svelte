<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { t } from '@rosela/i18n';
	import { Alert, Badge, Card } from '@rosela/ui';
	import FacilityTimeZone from '#lib/components/facility-time-zone.svelte';
	import { session } from '#lib/session.svelte.js';

	const f = $derived(session.facility?.facility);
</script>

<div class="space-y-1">
	<h1 class="text-2xl font-extrabold">Selamat datang, {session.me?.display_name}</h1>
	<p class="text-muted-foreground">
		Rosela-SIMRS fase 0: fondasi sistem, belum ada fitur pelayanan pasien.
	</p>
</div>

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

<Card title="Yang tersedia di fase 0">
	<ul class="list-inside list-disc space-y-1 text-sm text-muted-foreground">
		<li>Login dengan kata sandi Argon2id dan verifikasi dua langkah (TOTP)</li>
		<li>Peran dan izin per fasyankes, dengan pemilih fasyankes di atas</li>
		<li>Data master: unit, pegawai, tarif, dan pencarian ICD-10</li>
		<li>Log audit berantai yang tidak bisa diubah atau dihapus</li>
		<li>Registri dan statistik yang semuanya mati sampai admin memilih</li>
	</ul>
</Card>
