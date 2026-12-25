<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Asks the signed-in user whether an application that is not the
     hospital's own may sign them in with their Rosela account. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText } from '@rosela/i18n';
	import { Button, Card } from '@rosela/ui';
	import { onMount } from 'svelte';
	import { api, setCsrfToken } from '#lib/api.js';
	import FormError from '#lib/components/form-error.svelte';

	let info = $state<Schemas['SsoConsentInfo'] | null>(null);
	let failure = $state<string | null>(null);
	let busy = $state(false);
	let request: Record<string, string> = {};

	const labels: Record<string, string> = {
		openid: 'Mengetahui bahwa Anda memakai akun Rosela',
		profile: 'Nama dan nama pengguna Anda'
	};

	onMount(async () => {
		const search = new URLSearchParams(window.location.search);
		request = Object.fromEntries(search.entries());
		const me = await api.GET('/api/v1/auth/me');
		if (!me.data) {
			const next = `/api/v1/sso/authorize?${search.toString()}`;
			window.location.assign(`/login?next=${encodeURIComponent(next)}`);
			return;
		}
		setCsrfToken(me.data.csrf_token);
		const { data, error } = await api.GET('/api/v1/sso/consent', {
			params: { query: { client_id: request.client_id ?? '', scope: request.scope } }
		});
		if (data) info = data;
		else failure = errorText(error);
	});

	async function answer(approve: boolean) {
		busy = true;
		failure = null;
		const { data, error } = await api.POST('/api/v1/sso/consent', {
			body: {
				approve,
				request: { ...request, max_age: request.max_age ? Number(request.max_age) : undefined }
			}
		});
		busy = false;
		if (data) window.location.assign(data.redirect);
		else failure = errorText(error);
	}
</script>

<main class="mx-auto grid min-h-screen max-w-md content-center gap-4 p-6">
	<Card title={info ? `${info.name} ingin memakai akun Rosela Anda` : 'Izin aplikasi'}>
		{#if info}
			<p class="text-sm text-muted-foreground">
				Aplikasi ini bukan aplikasi internal rumah sakit. Jika Anda mengizinkan, aplikasi akan
				mendapat:
			</p>
			<ul class="mt-2 list-disc pl-5 text-sm">
				{#each info.scopes as s (s)}<li>{labels[s] ?? s}</li>{/each}
			</ul>
			<p class="mt-2 text-xs text-muted-foreground">
				Izin ini disimpan, dan Anda tidak akan ditanya lagi untuk aplikasi ini.
			</p>
			<div class="mt-4 flex gap-2">
				<Button loading={busy} onclick={() => answer(true)}>Izinkan</Button>
				<Button variant="outline" disabled={busy} onclick={() => answer(false)}>Tolak</Button>
			</div>
		{/if}
		<FormError message={failure} />
	</Card>
</main>
