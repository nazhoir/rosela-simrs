<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { goto } from '$app/navigation';
	import { mfaCodeForm } from '@rosela/forms';
	import { errorText, t } from '@rosela/i18n';
	import { Alert, Badge, Button, Card, Field, Input } from '@rosela/ui';
	import QRCode from 'qrcode';
	import { api } from '#lib/api.js';
	import FormError from '#lib/components/form-error.svelte';
	import { validate } from '#lib/forms.js';
	import { session } from '#lib/session.svelte.js';

	let enrollment = $state<{ secret: string; qr: string } | null>(null);
	let code = $state('');
	let codes = $state<string[] | null>(null);
	let failure = $state<string | null>(null);
	let busy = $state(false);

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
		if (data) codes = data.codes;
		else failure = errorText(error);
	}
</script>

<h1 class="text-2xl font-semibold">{t('nav.security')}</h1>

<Card
	title="Verifikasi dua langkah"
	description="Wajib untuk dokter, apoteker, admin dan siapa pun yang bisa melihat rekam medis."
>
	{#if codes}
		<div class="grid gap-4">
			<Alert tone="success">Verifikasi dua langkah aktif. Semua sesi lain sudah dikeluarkan.</Alert>
			<p class="text-sm">
				Simpan kode pemulihan ini di tempat aman. Masing-masing hanya bisa dipakai sekali dan tidak
				akan ditampilkan lagi.
			</p>
			<ul class="grid grid-cols-2 gap-2 font-mono text-sm sm:grid-cols-5">
				{#each codes as c (c)}<li class="rounded bg-muted px-2 py-1 text-center">{c}</li>{/each}
			</ul>
			<div><Button onclick={() => goto(resolve('/login'))}>Masuk lagi</Button></div>
		</div>
	{:else if session.me?.mfa_enabled}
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
