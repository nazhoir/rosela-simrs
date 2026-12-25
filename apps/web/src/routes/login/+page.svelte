<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { goto } from '$app/navigation';
	import { loginForm, mfaCodeForm } from '@rosela/forms';
	import { errorText, t } from '@rosela/i18n';
	import { Button, Card, Field, Input } from '@rosela/ui';
	import { onMount } from 'svelte';
	import { api, apiBase, isDesktop, rememberLogin, setCsrfToken } from '#lib/api.js';
	import Brand from '#lib/components/brand.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import ThemeToggle from '#lib/components/theme-toggle.svelte';
	import { validate } from '#lib/forms.js';
	import { passkeysSupported, usePasskey } from '#lib/passkey.js';
	import { session } from '#lib/session.svelte.js';

	let step = $state<'password' | 'mfa'>('password');
	/** Second factors of this account, the preferred one first. */
	let methods = $state<string[]>([]);
	let showCode = $state(false);
	let username = $state('');
	let password = $state('');
	let code = $state('');
	let errors = $state<Record<string, string>>({});
	let failure = $state<string | null>(session.ended ? t('login.session_ended') : null);
	let busy = $state(false);

	/**
	 * After signing in, go back to an application that asked Rosela to sign
	 * its user in. Only Rosela's own authorization endpoint is accepted, so
	 * the page cannot be used to send people to another site.
	 */
	function done() {
		const next = new URLSearchParams(window.location.search).get('next');
		if (next && next.startsWith('/api/v1/sso/authorize?')) window.location.assign(next);
		else goto(resolve('/(app)'));
	}

	/** Name of the single sign-on provider, when one is set up. */
	let ssoLabel = $state<string | null>(null);

	onMount(async () => {
		const { data } = await api.GET('/api/v1/setup/status');
		if (data?.needs_setup) goto(resolve('/setup'));
		const params = new URLSearchParams(window.location.search);
		const ssoError = params.get('sso_error');
		if (ssoError) failure = t(ssoError);
		// Back from the provider: the account still needs its second factor.
		if (params.get('sso') === 'mfa') {
			const pending = await api.GET('/api/v1/auth/mfa/methods');
			if (pending.data) {
				// The second-factor requests need the waiting session's CSRF token.
				setCsrfToken(pending.data.csrf_token);
				methods = pending.data.mfa_methods;
				showCode = !(methods.includes('passkey') && passkeysSupported());
				step = 'mfa';
			}
		}
		// The desktop shell talks to another origin and cannot follow the
		// provider's redirects back; it signs in with a password.
		if (!isDesktop) {
			const sso = await api.GET('/api/v1/auth/oidc');
			if (sso.data?.enabled) ssoLabel = sso.data.label ?? 'SSO';
		}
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
		rememberLogin(data);
		password = '';
		if (data.status === 'mfa_required') {
			methods = data.mfa_methods ?? [];
			showCode = !(methods.includes('passkey') && passkeysSupported());
			step = 'mfa';
		} else done();
	}

	async function signInWithPasskey() {
		failure = null;
		busy = true;
		try {
			const start = await api.POST('/api/v1/auth/mfa/passkey/start');
			if (!start.data) {
				failure = errorText(start.error);
				return;
			}
			let credential: Record<string, unknown>;
			try {
				credential = await usePasskey(start.data.options);
			} catch {
				failure = t('security.passkeys.cancelled');
				return;
			}
			const { data, error } = await api.POST('/api/v1/auth/mfa/passkey/finish', {
				body: { credential }
			});
			if (!data) {
				failure = errorText(error);
				return;
			}
			rememberLogin(data);
			done();
		} finally {
			busy = false;
		}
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
		rememberLogin(data);
		done();
	}
</script>

<main class="grid min-h-dvh place-items-center bg-muted/40 px-4 py-10">
	<div class="w-full max-w-sm space-y-6">
		<div class="flex items-center justify-between"><Brand /><ThemeToggle /></div>
		<Card
			title={step === 'password' ? 'Masuk' : 'Verifikasi dua langkah'}
			description={step === 'password'
				? 'Gunakan akun yang dibuat admin rumah sakit Anda.'
				: showCode
					? 'Masukkan 6 digit dari aplikasi autentikator, atau salah satu kode pemulihan.'
					: t('login.passkey_help')}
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
					{#if ssoLabel}
						<p class="text-center text-sm text-muted-foreground">{t('login.or')}</p>
						<Button variant="outline" href={`${apiBase}/api/v1/auth/oidc/start`}>
							{t('login.sso', { label: ssoLabel })}
						</Button>
					{/if}
				</form>
			{:else if !showCode}
				<div class="grid gap-4">
					<FormError message={failure} />
					<Button onclick={signInWithPasskey} loading={busy}>{t('login.passkey')}</Button>
					<Button variant="ghost" onclick={() => (showCode = true)}>{t('login.use_code')}</Button>
				</div>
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
					{#if methods.includes('passkey') && passkeysSupported()}
						<Button variant="ghost" onclick={() => (showCode = false)}>{t('login.passkey')}</Button>
					{/if}
				</form>
			{/if}
		</Card>
	</div>
</main>
