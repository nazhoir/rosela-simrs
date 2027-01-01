<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Tells everyone at work that the server is about to stop for an update,
     that it is away, and that the new version is up. Loading the page again
     is left to the user, who may be in the middle of a form. -->
<script lang="ts">
	import { Alert, Button } from '@rosela/ui';
	import { resolve } from '$app/paths';
	import { onMount } from 'svelte';
	import { poll } from '#lib/browser.js';
	import { formatTime } from '#lib/format.js';
	import { serverUpdate } from '#lib/server-update.svelte.js';

	let now = $state(Date.now());
	onMount(() => poll(() => (now = Date.now()), 10_000));

	const planned = $derived(serverUpdate.notice ? new Date(serverUpdate.notice.planned_at) : null);
	const minutes = $derived(planned ? Math.ceil((planned.getTime() - now) / 60_000) : 0);
</script>

{#if serverUpdate.notice && planned}
	<Alert>
		{#if serverUpdate.away}
			<strong>Server sedang diperbarui.</strong> Biarkan halaman ini terbuka; layanan kembali dalam beberapa
			menit.
		{:else if minutes > 0}
			<strong>Server akan diperbarui pukul {formatTime(planned.toISOString())} WIB</strong>
			({minutes} menit lagi) dan berhenti beberapa menit. Simpan pekerjaan Anda sebelum itu.
		{:else}
			<strong>Server segera berhenti beberapa menit untuk diperbarui.</strong> Simpan pekerjaan Anda sekarang.
		{/if}
	</Alert>
{:else if serverUpdate.appOffer}
	<Alert>
		<div class="flex flex-wrap items-center justify-between gap-3">
			<span>
				Server sudah memakai versi {serverUpdate.appOffer.version}. Aplikasi di komputer ini masih
				bisa dipakai, tetapi sebaiknya ikut diperbarui.
			</span>
			<Button size="sm" variant="outline" href={resolve('/(app)/settings/update')}>
				Perbarui aplikasi
			</Button>
		</div>
	</Alert>
{:else if serverUpdate.newVersion}
	<Alert tone="success">
		<div class="flex flex-wrap items-center justify-between gap-3">
			<span>
				Rosela-SIMRS {serverUpdate.newVersion} sudah terpasang. Simpan pekerjaan Anda, lalu muat ulang
				halaman ini.
			</span>
			<Button size="sm" variant="outline" onclick={() => location.reload()}>Muat ulang</Button>
		</div>
	</Alert>
{/if}
