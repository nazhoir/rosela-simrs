<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { goto } from '$app/navigation';
	import { mfaCodeForm } from '@rosela/forms';
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatDateTime, t } from '@rosela/i18n';
	import { Alert, Badge, Button, Card, Field, Input } from '@rosela/ui';
	import QRCode from 'qrcode';
	import { api } from '#lib/api.js';
	import FormError from '#lib/components/form-error.svelte';
	import { validate } from '#lib/forms.js';
	import { createPasskey, passkeysSupported } from '#lib/passkey.js';
	import PasswordForm from '#lib/components/password-form.svelte';
	import { session } from '#lib/session.svelte.js';
	import { onMount } from 'svelte';

	let enrollment = $state<{ secret: string; qr: string } | null>(null);
	let code = $state('');
	let codes = $state<string[] | null>(null);
	/** TOTP as the first factor ends every session, this one included. */
	let codesNeedSignIn = $state(false);
	let failure = $state<string | null>(null);
	let busy = $state(false);

	let passkeys = $state<Schemas['PasskeyInfo'][]>([]);
	let passkeyName = $state('');
	let passkeyNote = $state<string | null>(null);
	let passkeyBusy = $state(false);
	let sessions = $state<Schemas['SessionInfo'][]>([]);
	let notices = $state<Schemas['SecurityNotification'][]>([]);
	let sessionsNote = $state<string | null>(null);

	async function loadSecurity() {
		const [s, n, p] = await Promise.all([
			api.GET('/api/v1/auth/sessions'),
			api.GET('/api/v1/auth/notifications'),
			api.GET('/api/v1/auth/passkeys')
		]);
		sessions = s.data?.items ?? [];
		notices = n.data?.items ?? [];
		passkeys = p.data?.items ?? [];
	}

	async function addPasskey(e: SubmitEvent) {
		e.preventDefault();
		passkeyNote = null;
		const name = passkeyName.trim();
		if (!name) {
			passkeyNote = t('common.required');
			return;
		}
		passkeyBusy = true;
		try {
			const start = await api.POST('/api/v1/auth/passkeys/register/start');
			if (!start.data) {
				passkeyNote = errorText(start.error);
				return;
			}
			let credential: Record<string, unknown>;
			try {
				credential = await createPasskey(start.data.options);
			} catch {
				passkeyNote = t('security.passkeys.cancelled');
				return;
			}
			const { data, error } = await api.POST('/api/v1/auth/passkeys/register/finish', {
				body: { name, credential }
			});
			if (!data) {
				passkeyNote = errorText(error);
				return;
			}
			passkeyName = '';
			passkeyNote = t('security.passkeys.added', { name: data.passkey.name });
			if (data.recovery_codes) {
				codes = data.recovery_codes;
				codesNeedSignIn = false;
			}
			await session.load();
			await loadSecurity();
		} finally {
			passkeyBusy = false;
		}
	}

	async function removePasskey(id: string) {
		passkeyNote = null;
		const { error } = await api.DELETE('/api/v1/auth/passkeys/{passkey_id}', {
			params: { path: { passkey_id: id } }
		});
		if (error) passkeyNote = errorText(error);
		await loadSecurity();
	}

	onMount(loadSecurity);

	// Single sign-on: link a provider account to this account.
	let ssoLabel = $state<string | null>(null);
	let identities = $state<Schemas['SsoIdentity'][]>([]);
	let ssoNote = $state<string | null>(null);
	async function loadSso() {
		const status = await api.GET('/api/v1/auth/oidc');
		if (!status.data?.enabled) return;
		ssoLabel = status.data.label ?? 'SSO';
		identities = (await api.GET('/api/v1/auth/oidc/identities')).data?.items ?? [];
		if (new URLSearchParams(window.location.search).has('sso'))
			ssoNote = t('security.sso.linked', { label: ssoLabel });
	}
	onMount(loadSso);
	async function linkSso() {
		const { data, error } = await api.POST('/api/v1/auth/oidc/link');
		if (data) window.location.assign(data.authorization_url);
		else ssoNote = errorText(error);
	}
	async function unlinkSso() {
		const { error } = await api.DELETE('/api/v1/auth/oidc/identities');
		ssoNote = error ? errorText(error) : null;
		await loadSso();
	}
	// A new notice arrived on the event stream (for example a sign-in
	// elsewhere): show it and the new session without a reload.
	let seenNotices = session.noticeVersion;
	$effect(() => {
		if (session.noticeVersion !== seenNotices) {
			seenNotices = session.noticeVersion;
			void loadSecurity();
		}
	});

	/** A short, readable name for a device from its User-Agent. */
	function deviceName(s: Schemas['SessionInfo']): string {
		const ua = s.user_agent ?? '';
		const browser = /Edg\//.test(ua)
			? 'Edge'
			: /Firefox\//.test(ua)
				? 'Firefox'
				: /Chrome\//.test(ua)
					? 'Chrome'
					: /Safari\//.test(ua)
						? 'Safari'
						: null;
		const os = /Android/.test(ua)
			? 'Android'
			: /iPhone|iPad/.test(ua)
				? 'iOS'
				: /Windows/.test(ua)
					? 'Windows'
					: /Mac OS X/.test(ua)
						? 'macOS'
						: /Linux/.test(ua)
							? 'Linux'
							: null;
		const kind = t(s.kind === 'native' ? 'security.sessions.native' : 'security.sessions.browser');
		const name = [browser, os].filter(Boolean).join(' di ');
		return name
			? `${kind} ${name}`
			: ua
				? `${kind}: ${ua.slice(0, 60)}`
				: t('security.sessions.unknown_device');
	}

	async function revoke(id: string) {
		sessionsNote = null;
		const { error } = await api.DELETE('/api/v1/auth/sessions/{session_id}', {
			params: { path: { session_id: id } }
		});
		if (error) sessionsNote = errorText(error);
		await loadSecurity();
	}

	async function revokeOthers() {
		sessionsNote = null;
		const { data, error } = await api.POST('/api/v1/auth/sessions/revoke-others');
		sessionsNote = data
			? t('security.sessions.revoked_others', { count: data.ended })
			: errorText(error);
		await loadSecurity();
	}

	function noticeText(n: Schemas['SecurityNotification']): string {
		const d = n.details as { user_agent?: string | null };
		return t(`security.notice.${n.kind}`, {
			device: d.user_agent ? d.user_agent.slice(0, 80) : t('security.sessions.unknown_device')
		});
	}

	async function markRead(id?: string) {
		if (id) {
			await api.POST('/api/v1/auth/notifications/{notification_id}/read', {
				params: { path: { notification_id: id } }
			});
		} else {
			await api.POST('/api/v1/auth/notifications/read-all');
		}
		await loadSecurity();
		await session.loadNotices();
	}

	async function start() {
		failure = null;
		const { data, error } = await api.POST('/api/v1/auth/mfa/totp/setup');
		if (!data) {
			failure = errorText(error);
			return;
		}
		enrollment = {
			secret: data.secret_base32,
			qr: await QRCode.toDataURL(data.otpauth_uri, { margin: 1, width: 200 })
		};
	}

	async function confirm(e: SubmitEvent) {
		e.preventDefault();
		failure = null;
		const v = validate(mfaCodeForm, { code });
		if (v.errors) {
			failure = v.errors.code ?? null;
			return;
		}
		busy = true;
		const { data, error } = await api.POST('/api/v1/auth/mfa/totp/confirm', { body: { code } });
		busy = false;
		if (!data) {
			failure = errorText(error);
			return;
		}
		enrollment = null;
		if (data.codes.length > 0) {
			codes = data.codes;
			codesNeedSignIn = true;
		} else {
			await session.load();
		}
	}
</script>

<h1 class="text-2xl font-extrabold">{t('nav.security')}</h1>

{#if session.me?.passkeys_available}
	<Card title={t('security.passkeys.title')} description={t('security.passkeys.help')}>
		<div class="grid gap-4">
			{#if passkeys.length === 0}
				<p class="text-sm text-muted-foreground">{t('security.passkeys.empty')}</p>
			{:else}
				<ul class="grid gap-3">
					{#each passkeys as k (k.id)}
						<li class="flex flex-wrap items-center justify-between gap-3">
							<div class="grid gap-1">
								<p class="text-sm font-medium">{k.name}</p>
								<p class="text-xs text-muted-foreground">
									{t('security.passkeys.created', {
										time: formatDateTime(k.created_at)
									})}{#if k.last_used_at},
										{t('security.passkeys.last_used', {
											time: formatDateTime(k.last_used_at)
										})}{/if}
								</p>
							</div>
							<Button variant="ghost" size="sm" onclick={() => removePasskey(k.id)}>
								{t('security.passkeys.remove')}
							</Button>
						</li>
					{/each}
				</ul>
			{/if}
			{#if passkeysSupported()}
				<form class="flex flex-wrap items-end gap-3" onsubmit={addPasskey}>
					<Field label={t('security.passkeys.name')} id="passkey-name">
						<Input
							id="passkey-name"
							bind:value={passkeyName}
							placeholder={t('security.passkeys.name_hint')}
							maxlength={60}
						/>
					</Field>
					<Button type="submit" loading={passkeyBusy}>{t('security.passkeys.add')}</Button>
				</form>
			{:else}
				<p class="text-sm text-muted-foreground">{t('security.passkeys.unsupported')}</p>
			{/if}
			{#if passkeyNote}<p class="text-sm text-muted-foreground">{passkeyNote}</p>{/if}
		</div>
	</Card>
{/if}

<Card
	title={session.me?.passkeys_available ? 'Aplikasi autentikator' : 'Verifikasi dua langkah'}
	description="Wajib untuk dokter, apoteker, admin dan siapa pun yang bisa melihat rekam medis."
>
	{#if codes}
		<div class="grid gap-4">
			<Alert tone="success">
				Verifikasi dua langkah aktif. {codesNeedSignIn
					? 'Semua sesi sudah dikeluarkan.'
					: 'Semua sesi lain sudah dikeluarkan.'}
			</Alert>
			<p class="text-sm">
				Simpan kode pemulihan ini di tempat aman. Masing-masing hanya bisa dipakai sekali dan tidak
				akan ditampilkan lagi.
			</p>
			<ul class="grid grid-cols-2 gap-2 font-mono text-sm sm:grid-cols-5">
				{#each codes as c (c)}<li class="rounded bg-muted px-2 py-1 text-center">{c}</li>{/each}
			</ul>
			{#if codesNeedSignIn}
				<div><Button onclick={() => goto(resolve('/login'))}>Masuk lagi</Button></div>
			{:else}
				<div>
					<Button variant="outline" onclick={() => (codes = null)}>Sudah saya simpan</Button>
				</div>
			{/if}
		</div>
	{:else if session.me?.totp_enabled}
		<Badge tone="success">Aktif</Badge>
	{:else if enrollment}
		<form class="grid gap-4 sm:grid-cols-[auto_1fr]" onsubmit={confirm}>
			<img
				src={enrollment.qr}
				alt="Kode QR untuk aplikasi autentikator"
				class="rounded-md border bg-white p-2"
				width="200"
				height="200"
			/>
			<div class="grid content-start gap-4">
				<p class="text-sm">
					Pindai kode QR dengan aplikasi autentikator, atau masukkan kunci ini secara manual:
				</p>
				<code class="rounded bg-muted px-2 py-1 text-sm break-all">{enrollment.secret}</code>
				<Field label="Kode 6 digit dari aplikasi" id="code">
					<Input id="code" bind:value={code} inputmode="numeric" autocomplete="one-time-code" />
				</Field>
				<FormError message={failure} />
				<div><Button type="submit" loading={busy}>Aktifkan</Button></div>
			</div>
		</form>
	{:else}
		<div class="grid gap-3">
			<p class="text-sm text-muted-foreground">
				Belum aktif. Siapkan aplikasi autentikator di ponsel Anda.
			</p>
			<FormError message={failure} />
			<div><Button onclick={start}>Mulai pengaturan</Button></div>
		</div>
	{/if}
</Card>

<Card title={t('security.notices.title')}>
	{#snippet actions()}
		{#if notices.some((n) => !n.read_at)}
			<Button variant="outline" size="sm" onclick={() => markRead()}>
				{t('security.notices.mark_all_read')}
			</Button>
		{/if}
	{/snippet}
	{#if notices.length === 0}
		<p class="text-sm text-muted-foreground">{t('security.notices.empty')}</p>
	{:else}
		<ul class="grid gap-3">
			{#each notices as n (n.id)}
				<li class="flex flex-wrap items-start justify-between gap-3">
					<div class="grid gap-1">
						<p class="text-sm {n.read_at ? 'text-muted-foreground' : 'font-medium'}">
							{noticeText(n)}
						</p>
						<p class="text-xs text-muted-foreground">
							{formatDateTime(n.created_at)}{#if (n.details as { ip?: string }).ip}
								· IP {(n.details as { ip?: string }).ip}{/if}
						</p>
					</div>
					{#if !n.read_at}
						<Button variant="ghost" size="sm" onclick={() => markRead(n.id)}>
							{t('security.notices.mark_read')}
						</Button>
					{/if}
				</li>
			{/each}
		</ul>
	{/if}
</Card>

<Card title={t('security.sessions.title')} description={t('security.sessions.help')}>
	{#snippet actions()}
		{#if sessions.length > 1}
			<Button variant="outline" size="sm" onclick={revokeOthers}>
				{t('security.sessions.revoke_others')}
			</Button>
		{/if}
	{/snippet}
	<ul class="grid gap-3">
		{#each sessions as s (s.id)}
			<li class="flex flex-wrap items-center justify-between gap-3">
				<div class="grid gap-1">
					<p class="flex items-center gap-2 text-sm font-medium">
						{deviceName(s)}
						{#if s.current}<Badge tone="success">{t('security.sessions.current')}</Badge>{/if}
					</p>
					<p class="text-xs text-muted-foreground">
						{t('security.sessions.last_seen', { time: formatDateTime(s.last_seen_at) })} ·
						{t('security.sessions.signed_in', { time: formatDateTime(s.created_at) })}{#if s.ip}
							· IP {s.ip}{/if}
					</p>
				</div>
				{#if !s.current}
					<Button variant="ghost" size="sm" onclick={() => revoke(s.id)}>
						{t('security.sessions.revoke')}
					</Button>
				{/if}
			</li>
		{/each}
	</ul>
	{#if sessionsNote}<p class="mt-3 text-sm text-muted-foreground">{sessionsNote}</p>{/if}
</Card>

<PasswordForm />

{#if ssoLabel}
	<Card title={t('security.sso.title')} description={t('security.sso.help', { label: ssoLabel })}>
		<div class="grid gap-3">
			{#if ssoNote}<p class="text-sm text-muted-foreground" role="status">{ssoNote}</p>{/if}
			{#each identities as id (id.issuer)}
				<p class="text-sm">
					<span class="font-medium">{id.email ?? id.issuer}</span>
					<span class="text-muted-foreground">· {id.issuer}</span>
				</p>
			{:else}
				<p class="text-sm text-muted-foreground">{t('security.sso.none')}</p>
			{/each}
			<div>
				{#if identities.length > 0}
					<Button variant="outline" onclick={unlinkSso}>{t('security.sso.unlink')}</Button>
				{:else}
					<Button variant="outline" onclick={linkSso}>
						{t('security.sso.link', { label: ssoLabel })}
					</Button>
				{/if}
			</div>
		</div>
	</Card>
{/if}
