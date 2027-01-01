<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- In the desktop app: sends a first start to the mode choice, and in the
     single-PC mode waits until the server on this computer is ready. In a
     browser it only shows the page. -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import { Alert, Button, Card, Collapsible } from '@rosela/ui';
	import type { Snippet } from 'svelte';
	import { onMount } from 'svelte';
	import Brand from '#lib/components/brand.svelte';
	import {
		appUpdate,
		desktop,
		localServer,
		reasonOf,
		restartApp,
		type AppUpdateStatus,
		type LocalStatus
	} from '#lib/desktop.js';

	let { children }: { children: Snippet } = $props();

	const onModePage = $derived(page.url.pathname.startsWith('/desktop'));
	let status = $state<LocalStatus | null>(null);
	let waited = $state(0);
	/** Set when the server does not start after an update of the app. */
	let update = $state<AppUpdateStatus | null>(null);
	let goingBack = $state(false);
	let failure = $state<string | null>(null);

	onMount(() => {
		if (desktop.needsMode && !onModePage) goto(resolve('/desktop'));
		if (!desktop.isLocal) return;
		let stopped = false;
		const poll = async () => {
			while (!stopped) {
				try {
					status = await localServer.status();
				} catch {
					status = null;
				}
				if (status && status.state !== 'starting') {
					if (status.state === 'failed') update = await appUpdate.status().catch(() => null);
					return;
				}
				waited += 1;
				await new Promise((r) => setTimeout(r, 500));
			}
		};
		poll();
		return () => {
			stopped = true;
		};
	});

	async function goBack() {
		failure = null;
		goingBack = true;
		try {
			await appUpdate.goBack();
		} catch (e) {
			failure = reasonOf(e);
		}
		goingBack = false;
	}

	const ready = $derived(!desktop.isLocal || status?.state === 'ready');
</script>

{#if ready || onModePage}
	{@render children()}
{:else}
	<main class="grid min-h-dvh place-items-center bg-muted/40 px-4">
		<div class="w-full max-w-md space-y-6">
			<Brand size={36} />
			{#if status?.state === 'failed' || status?.state === 'stopped'}
				<Card title="Server di komputer ini belum berjalan">
					<div class="space-y-4">
						<Alert tone="danger">
							{status.state === 'failed'
								? 'Database dan server Rosela gagal dinyalakan.'
								: 'Server dihentikan. Mulai ulang aplikasi untuk memakainya lagi.'}
						</Alert>
						{#if status.error}
							<Collapsible.Root class="text-xs text-muted-foreground">
								<Collapsible.Trigger
									class="cursor-pointer text-left underline-offset-4 hover:underline"
								>
									Rincian teknis
								</Collapsible.Trigger>
								<Collapsible.Content>
									<pre class="mt-2 max-h-48 overflow-auto whitespace-pre-wrap">{status.error}</pre>
								</Collapsible.Content>
							</Collapsible.Root>
						{/if}
						<p class="text-sm text-muted-foreground">
							Data tetap aman di {status.data_dir}. Catatan lengkap ada di folder logs di dalamnya.
						</p>
						{#if update?.can_go_back && update.last}
							<Alert>
								Ini terjadi setelah aplikasi diperbarui ke versi {update.last.to}. Anda bisa kembali
								ke versi {update.last.from}; data dikembalikan dari cadangan yang dibuat sesaat
								sebelum pembaruan.
							</Alert>
							{#if failure}<Alert tone="danger">{failure}</Alert>{/if}
							<Button loading={goingBack} onclick={goBack}>
								Kembali ke versi {update.last.from}
							</Button>
						{/if}
						<div class="flex flex-wrap gap-2">
							<Button
								variant={update?.can_go_back ? 'outline' : 'default'}
								disabled={goingBack}
								onclick={() => restartApp()}
							>
								Coba lagi
							</Button>
							<Button variant="outline" href={resolve('/desktop')}>Pilih cara lain</Button>
						</div>
					</div>
				</Card>
			{:else}
				<Card title="Menyiapkan Rosela di komputer ini">
					<div class="space-y-3" aria-live="polite">
						<div class="h-2 overflow-hidden rounded-full bg-muted">
							<div class="h-full w-1/3 animate-pulse rounded-full bg-primary"></div>
						</div>
						<p class="text-sm text-muted-foreground">
							Menyalakan database dan server. Pada pemakaian pertama dan saat ada cadangan harian,
							ini bisa memakan waktu sekitar satu menit.
						</p>
						{#if waited > 120}
							<p class="text-sm text-muted-foreground">
								Masih berjalan, mohon tunggu sebentar lagi.
							</p>
						{/if}
					</div>
				</Card>
			{/if}
		</div>
	</main>
{/if}
