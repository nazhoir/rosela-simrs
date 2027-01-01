<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The desktop app's own update. Connected to a server it moves to the
     server's version; in the single-PC mode to the newest release, and the
     server and its data on this computer with it. -->
<script lang="ts">
	import { t } from '@rosela/i18n';
	import { Alert, Button, Card, Dialog, Progress } from '@rosela/ui';
	import { onMount } from 'svelte';
	import { api } from '#lib/api.js';
	import { openExternal, poll } from '#lib/browser.js';
	import {
		appUpdate,
		desktop,
		reasonOf,
		type AppUpdateOffer,
		type AppUpdateStatus
	} from '#lib/desktop.js';
	import Facts from '#lib/components/facts.svelte';
	import FormActions from '#lib/components/form-actions.svelte';
	import FormError from '#lib/components/form-error.svelte';

	let info = $state<AppUpdateStatus | null>(null);
	let offer = $state<AppUpdateOffer | null>(null);
	let checked = $state(false);
	let checking = $state(false);
	let installing = $state(false);
	let confirming = $state(false);
	let failure = $state<string | null>(null);

	const last = $derived(info?.last ?? null);
	const step = $derived(
		info?.step &&
			{
				downloading: 'Mengunduh dan memeriksa versi baru',
				backing_up: 'Mencadangkan data',
				installing: 'Memasang; aplikasi akan terbuka lagi sendiri'
			}[info.step]
	);

	const load = async () => {
		info = await appUpdate.status().catch(() => info);
	};
	onMount(() => void load());

	async function check() {
		failure = null;
		checking = true;
		checked = false;
		try {
			let server: string | null = null;
			if (!desktop.isLocal) {
				const { data } = await api.GET('/api/v1/health');
				if (!data) throw new Error(t('common.network'));
				server = data.version;
			}
			offer = await appUpdate.check(server);
			checked = true;
		} catch (e) {
			failure = reasonOf(e);
		}
		checking = false;
	}

	async function install(e: SubmitEvent) {
		e.preventDefault();
		if (!offer) return;
		failure = null;
		confirming = false;
		installing = true;
		const stop = poll(load, 500);
		try {
			await appUpdate.install(offer.version);
		} catch (err) {
			failure = reasonOf(err);
		}
		stop();
		installing = false;
		void load();
	}
</script>

<FormError message={failure} />

{#if info}
	<Card title="Aplikasi di komputer ini">
		<div class="space-y-4">
			<Facts items={[['Versi terpasang', info.version]]} />
			{#if !info.available}
				<Alert>{t('system.update.reason.no_key')}</Alert>
			{:else if installing || info.step}
				<div class="space-y-3" aria-live="polite">
					<p class="text-sm font-semibold">{step ?? 'Memulai'}</p>
					<Progress value={info.progress ?? null} aria-label="Kemajuan pembaruan" />
				</div>
			{:else}
				{#if offer}
					<div class="space-y-3 rounded-md border p-4">
						<div>
							<p class="font-semibold">
								Versi {offer.version} tersedia{desktop.isLocal ? '' : ', sama dengan server'}
							</p>
							<Button
								variant="link"
								class="h-auto p-0 font-medium text-primary underline"
								onclick={() => openExternal(offer!.page)}
							>
								Lihat catatan rilis
							</Button>
						</div>
						<Button onclick={() => (confirming = true)}>Perbarui ke {offer.version}</Button>
					</div>
				{:else if checked}
					<Alert tone="success">
						{desktop.isLocal
							? 'Aplikasi sudah memakai versi terbaru.'
							: 'Aplikasi tidak perlu diperbarui untuk server ini.'}
					</Alert>
				{/if}
				<Button variant="outline" loading={checking} onclick={check}>Periksa pembaruan</Button>
				{#if last?.outcome === 'done' && last.to === info.version}
					<p class="text-sm text-muted-foreground">
						Terakhir diperbarui dari versi {last.from}.
					</p>
				{:else if last?.outcome === 'failed'}
					<Alert tone="danger">
						Pembaruan ke {last.to} tidak jadi dipasang; versi {last.from} tetap dipakai dan data tidak
						berubah.
						{#if last.error}<span class="mt-2 block">
								{t(`system.update.reason.${last.error}`)}
							</span>{/if}
					</Alert>
				{:else if last?.outcome === 'went_back'}
					<Alert>
						Versi {last.to} tidak bisa berjalan di komputer ini, jadi versi {last.from} dan datanya dikembalikan.
					</Alert>
				{/if}
			{/if}
		</div>
	</Card>
{/if}

<Dialog
	bind:open={confirming}
	title={`Perbarui aplikasi ke ${offer?.version ?? ''}`}
	description="Aplikasi ditutup dan terbuka lagi sendiri. Simpan pekerjaan Anda lebih dulu."
>
	<form class="grid gap-4" onsubmit={install}>
		<ul class="list-disc space-y-1 ps-5 text-sm text-muted-foreground">
			{#if desktop.isLocal}
				<li>Server di komputer ini ikut diperbarui dan berhenti selama itu.</li>
				<li>Data dicadangkan lebih dulu, dan bisa dikembalikan bila versi baru gagal berjalan.</li>
			{/if}
			<li>Komputer mungkin meminta izin atau kata sandi untuk memasang aplikasi.</li>
			<li>Jangan matikan komputer sampai aplikasi terbuka lagi.</li>
		</ul>
		<FormActions label="Perbarui sekarang" oncancel={() => (confirming = false)} />
	</form>
</Dialog>
