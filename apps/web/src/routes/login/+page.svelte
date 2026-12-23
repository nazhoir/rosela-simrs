<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { goto } from '$app/navigation';
	import { loginForm, mfaCodeForm } from '@rosela/forms';
	import { errorText } from '@rosela/i18n';
	import { Button, Card, Field, Input } from '@rosela/ui';
	import { onMount } from 'svelte';
	import { api, setCsrfToken } from '#lib/api.js';
	import Brand from '#lib/components/brand.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import ThemeToggle from '#lib/components/theme-toggle.svelte';
	import { validate } from '#lib/forms.js';

	let step = $state<'password' | 'mfa'>('password');
	let username = $state('');
	let password = $state('');
	let code = $state('');
	let errors = $state<Record<string, string>>({});
	let failure = $state<string | null>(null);
	let busy = $state(false);

	onMount(async () => {
		const { data } = await api.GET('/api/v1/setup/status');
		if (data?.needs_setup) goto(resolve('/setup'));
	});

	async function submitPassword(e: SubmitEvent) {
		e.preventDefault();
		failure = null;
		const v = validate(loginForm, { username, password });
		errors = v.errors ?? {};
		if (!v.data) return;
		busy = true;
		const { data, error } = await api.POST('/api/v1/auth/login', { body: v.data });
		busy = false;
		if (!data) {
			failure = errorText(error);
			return;
		}
		setCsrfToken(data.csrf_token);
		password = '';
		if (data.status === 'mfa_required') step = 'mfa';
		else goto(resolve('/(app)'));
	}

	async function submitCode(e: SubmitEvent) {
		e.preventDefault();
		failure = null;
		const v = validate(mfaCodeForm, { code });
		errors = v.errors ?? {};
		if (!v.data) return;
		busy = true;
		const { data, error } = await api.POST('/api/v1/auth/mfa/verify', { body: v.data });
		busy = false;
		if (!data) {
			failure = errorText(error);
			return;
		}
		setCsrfToken(data.csrf_token);
		goto(resolve('/(app)'));
	}
</script>

<main class="grid min-h-dvh place-items-center bg-muted/40 px-4 py-10">
	<div class="w-full max-w-sm space-y-6">
		<div class="flex items-center justify-between"><Brand /><ThemeToggle /></div>
		<Card
			title={step === 'password' ? 'Masuk' : 'Verifikasi dua langkah'}
			description={step === 'password'
				? 'Gunakan akun yang dibuat admin rumah sakit Anda.'
				: 'Masukkan 6 digit dari aplikasi autentikator, atau salah satu kode pemulihan.'}
		>
			{#if step === 'password'}
				<form class="grid gap-4" onsubmit={submitPassword} novalidate>
					<FormError message={failure} />
					<Field label="Nama pengguna" id="username" error={errors.username}>
						<Input
							id="username"
							bind:value={username}
							autocomplete="username"
							autocapitalize="none"
							invalid={!!errors.username}
						/>
					</Field>
					<Field label="Kata sandi" id="password" error={errors.password}>
						<Input
							id="password"
							type="password"
							bind:value={password}
							autocomplete="current-password"
							invalid={!!errors.password}
						/>
					</Field>
					<Button type="submit" loading={busy}>Masuk</Button>
				</form>
			{:else}
				<form class="grid gap-4" onsubmit={submitCode} novalidate>
					<FormError message={failure} />
					<Field label="Kode verifikasi" id="code" error={errors.code}>
						<Input
							id="code"
							bind:value={code}
							inputmode="numeric"
							autocomplete="one-time-code"
							invalid={!!errors.code}
						/>
					</Field>
					<Button type="submit" loading={busy}>Verifikasi</Button>
				</form>
			{/if}
		</Card>
	</div>
</main>
