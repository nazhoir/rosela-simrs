<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Desktop app only: how this computer runs Rosela. Chosen on the first
     start; can be changed later (the single-PC data stays on the computer). -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { Alert, Button, Card, Field, Input } from '@rosela/ui';
	import Brand from '#lib/components/brand.svelte';
	import ThemeToggle from '#lib/components/theme-toggle.svelte';
	import { chooseMode, desktop } from '#lib/desktop.js';

	let serverUrl = $state(desktop.defaultServerUrl ?? '');
	let failure = $state<string | null>(null);
	let busy = $state<'local' | 'remote' | null>(null);

	async function pick(mode: 'local' | 'remote') {
		failure = null;
		if (mode === 'remote' && !/^https:\/\/[^/\s?#@]+\/?$/.test(serverUrl.trim())) {
			failure =
				'Isi alamat server yang diawali https://, tanpa garis miring dan jalur di belakangnya.';
			return;
		}
		busy = mode;
		try {
			// The app starts again in the chosen mode.
			await chooseMode(mode, mode === 'remote' ? serverUrl.trim() : undefined);
		} catch (e) {
			failure = `Belum bisa disimpan: ${String(e)}`;
			busy = null;
		}
	}
</script>

<main class="min-h-dvh bg-muted/40 px-4 py-10">
	<div class="mx-auto w-full max-w-3xl space-y-6">
		<div class="flex items-center justify-between"><Brand /><ThemeToggle /></div>
		<div>
			<h1 class="text-2xl font-extrabold">Cara menjalankan Rosela di komputer ini</h1>
			<p class="text-sm text-muted-foreground">
				Pilihan ini disimpan di komputer ini dan bisa diubah lagi nanti.
			</p>
		</div>

		{#if !desktop.present}
			<Alert>Halaman ini hanya untuk aplikasi desktop Rosela-SIMRS.</Alert>
		{:else}
			{#if desktop.mode}
				<Alert>
					Saat ini: {desktop.mode === 'local'
						? 'satu komputer ini saja'
						: 'tersambung ke server rumah sakit'}.
					<a class="font-medium text-primary underline" href={resolve('/login')}>Kembali</a>
				</Alert>
			{/if}
			{#if failure}<Alert tone="danger">{failure}</Alert>{/if}

			<div class="grid gap-4 md:grid-cols-2">
				<Card title="Satu komputer ini saja">
					<div class="flex h-full flex-col gap-3 text-sm">
						<p>
							Untuk praktik dokter mandiri atau klinik kecil. Database dan server Rosela berjalan di
							komputer ini, tanpa server terpisah dan tanpa internet.
						</p>
						<ul class="list-disc space-y-1 ps-5 text-muted-foreground">
							<li>Data tersimpan di komputer ini dan dicadangkan otomatis setiap hari.</li>
							<li>
								Hanya komputer ini yang bisa memakai Rosela. Komputer lain, HP, kios dan layar
								antrean belum bisa tersambung.
							</li>
							<li>Integrasi BPJS dan SATUSEHAT tetap butuh internet saat dipakai.</li>
						</ul>
						<div class="mt-auto pt-2">
							<Button
								loading={busy === 'local'}
								disabled={busy !== null}
								onclick={() => pick('local')}
							>
								Pakai di komputer ini
							</Button>
						</div>
					</div>
				</Card>

				<Card title="Sambungkan ke server rumah sakit">
					<form
						class="flex h-full flex-col gap-3 text-sm"
						onsubmit={(e) => (e.preventDefault(), pick('remote'))}
					>
						<p>
							Untuk rumah sakit atau klinik yang sudah memasang server Rosela. Komputer ini menjadi
							loket atau ruang pelayanan.
						</p>
						<Field label="Alamat server" id="server-url">
							<Input
								id="server-url"
								bind:value={serverUrl}
								placeholder="https://simrs.rs-contoh.id"
								autocomplete="url"
							/>
						</Field>
						{#if desktop.mode === 'local'}
							<p class="text-muted-foreground">
								Data di komputer ini tidak dihapus dan dipakai lagi bila Anda kembali ke pilihan
								satu komputer.
							</p>
						{/if}
						<div class="mt-auto pt-2">
							<Button
								type="submit"
								variant="outline"
								loading={busy === 'remote'}
								disabled={busy !== null}
							>
								Sambungkan
							</Button>
						</div>
					</form>
				</Card>
			</div>
		{/if}
	</div>
</main>
