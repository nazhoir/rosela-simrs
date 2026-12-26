<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- First-run wizard: facility, administrator, registry and statistics. -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { goto } from '$app/navigation';
	import type { Schemas } from '@rosela/api-client';
	import { adminForm, facilityForm } from '@rosela/forms';
	import { errorText, t } from '@rosela/i18n';
	import { Alert, Button, Card, Checkbox, Field, Input, Select } from '@rosela/ui';
	import { onMount } from 'svelte';
	import { api } from '#lib/api.js';
	import { desktop, localServer } from '#lib/desktop.js';
	import Brand from '#lib/components/brand.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import ThemeToggle from '#lib/components/theme-toggle.svelte';
	import { validate } from '#lib/forms.js';

	const steps = ['Fasyankes', 'Akun admin', 'Registri dan statistik'];
	const kinds = [
		'clinic',
		'hospital_d',
		'hospital_c',
		'hospital_b',
		'hospital_a',
		'other'
	] as const;

	let step = $state(0);
	let token = $state('');
	/** The single-PC mode knows its own token: no need to type it. */
	let tokenKnown = $state(false);
	let facility = $state({
		code: '',
		name: '',
		kind: 'clinic' as (typeof kinds)[number],
		time_zone: 'wib' as 'wib' | 'wita' | 'wit',
		regency: '',
		province: ''
	});
	let admin = $state({ username: '', display_name: '', password: '', password_confirm: '' });
	let telemetry = $state({
		update_check: false,
		register_facility: false,
		public_listing: false,
		basic_stats: false,
		contact_email: ''
	});
	let errors = $state<Record<string, string>>({});
	let failure = $state<string | null>(null);
	let busy = $state(false);
	let preview = $state<Schemas['TelemetryPreview'] | null>(null);

	onMount(async () => {
		const { data } = await api.GET('/api/v1/setup/status');
		if (data && !data.needs_setup) goto(resolve('/login'));
		if (desktop.isLocal) {
			const status = await localServer.status().catch(() => null);
			if (status?.setup_token) {
				token = status.setup_token;
				tokenKnown = true;
				facility.kind = 'clinic';
			}
		}
	});

	function next() {
		failure = null;
		if (step === 0) {
			const v = validate(facilityForm, facility);
			errors = v.errors ?? {};
			if (!token.trim()) errors = { ...errors, token: t('common.required') };
			if (Object.keys(errors).length) return;
		}
		if (step === 1) {
			const v = validate(adminForm, admin);
			errors = v.errors ?? {};
			if (v.errors) return;
		}
		step += 1;
	}

	function telemetryBody() {
		return {
			...telemetry,
			public_listing: telemetry.register_facility && telemetry.public_listing,
			contact_email: telemetry.contact_email.trim() || null
		};
	}

	async function showPreview() {
		failure = null;
		const { data, error } = await api.POST('/api/v1/setup/telemetry-preview', {
			body: { setup_token: token.trim(), facility, telemetry: telemetryBody() }
		});
		if (data) preview = data;
		else failure = errorText(error);
	}

	async function finish() {
		failure = null;
		busy = true;
		const { error, response } = await api.POST('/api/v1/setup', {
			body: {
				setup_token: token.trim(),
				facility,
				admin: {
					username: admin.username,
					display_name: admin.display_name,
					password: admin.password
				},
				telemetry: telemetryBody()
			}
		});
		busy = false;
		if (response.ok) goto(resolve('/login'));
		else failure = errorText(error);
	}

	const options: {
		key: 'update_check' | 'register_facility' | 'public_listing' | 'basic_stats';
		title: string;
		text: string;
	}[] = [
		{
			key: 'update_check',
			title: 'Cek pembaruan',
			text: 'Sekali sehari mengirim versi Rosela, sistem operasi dan ID instalasi acak, untuk memberi tahu bila ada versi baru.'
		},
		{
			key: 'register_facility',
			title: 'Daftarkan fasyankes',
			text: 'Mengirim nama, jenis, kabupaten/kota dan provinsi fasyankes, serta email admin bila diisi, ke registri proyek.'
		},
		{
			key: 'public_listing',
			title: 'Tampilkan di daftar pengguna publik',
			text: 'Mengizinkan nama dan kota fasyankes tampil di situs proyek. Hanya berlaku bila fasyankes didaftarkan.'
		},
		{
			key: 'basic_stats',
			title: 'Statistik dasar',
			text: 'Sekali sebulan mengirim versi, modul aktif, jumlah fasyankes, serta rentang jumlah pengguna, kunjungan dan tempat tidur.'
		}
	];
</script>

<main class="min-h-dvh bg-muted/40 px-4 py-10">
	<div class="mx-auto w-full max-w-2xl space-y-6">
		<div class="flex items-center justify-between"><Brand /><ThemeToggle /></div>
		<ol class="flex flex-wrap gap-2 text-sm" aria-label="Langkah pemasangan">
			{#each steps as label, i (label)}
				<li
					class="rounded-full px-3 py-1 {i === step
						? 'bg-primary text-primary-foreground'
						: i < step
							? 'bg-secondary text-secondary-foreground'
							: 'bg-card text-muted-foreground border'}"
					aria-current={i === step ? 'step' : undefined}
				>
					{i + 1}. {label}
				</li>
			{/each}
		</ol>

		<FormError message={failure} />

		{#if step === 0}
			<Card
				title="Pemasangan awal"
				description="Buat fasyankes pertama. Fasyankes lain bisa ditambah nanti dari aplikasi."
			>
				<div class="grid gap-4">
					{#if !tokenKnown}
						<Field
							label="Token pemasangan"
							id="token"
							hint="Tertulis di log API saat pertama kali dijalankan (setup_token)."
							error={errors.token}
						>
							<Input id="token" bind:value={token} autocomplete="off" invalid={!!errors.token} />
						</Field>
					{/if}
					<div class="grid gap-4 sm:grid-cols-2">
						<Field label="Kode fasyankes" id="code" hint="Contoh: RSUD-SEHAT" error={errors.code}>
							<Input id="code" bind:value={facility.code} invalid={!!errors.code} />
						</Field>
						<Field label="Jenis" id="kind">
							<Select id="kind" bind:value={facility.kind}>
								{#each kinds as k (k)}<option value={k}>{t(`facility.kind.${k}`)}</option>{/each}
							</Select>
						</Field>
					</div>
					<Field label="Nama fasyankes" id="name" error={errors.name}>
						<Input id="name" bind:value={facility.name} invalid={!!errors.name} />
					</Field>
					<div class="grid gap-4 sm:grid-cols-2">
						<Field label="Kabupaten/kota" id="regency">
							<Input id="regency" bind:value={facility.regency} />
						</Field>
						<Field label="Provinsi" id="province">
							<Input id="province" bind:value={facility.province} />
						</Field>
					</div>
					<Field
						label="Zona waktu"
						id="time_zone"
						hint="Menentukan tanggal kunjungan dan hari jadwal praktik."
					>
						<Select id="time_zone" bind:value={facility.time_zone}>
							{#each ['wib', 'wita', 'wit'] as z (z)}
								<option value={z}>{t(`facility.time_zone.${z}`)}</option>
							{/each}
						</Select>
					</Field>
				</div>
			</Card>
		{:else if step === 1}
			<Card
				title="Akun admin sistem"
				description="Akun ini memegang semua izin. Aktifkan verifikasi dua langkah setelah masuk."
			>
				<div class="grid gap-4">
					<div class="grid gap-4 sm:grid-cols-2">
						<Field label="Nama pengguna" id="username" error={errors.username}>
							<Input
								id="username"
								bind:value={admin.username}
								autocomplete="username"
								autocapitalize="none"
								invalid={!!errors.username}
							/>
						</Field>
						<Field label="Nama tampilan" id="display_name" error={errors.display_name}>
							<Input
								id="display_name"
								bind:value={admin.display_name}
								invalid={!!errors.display_name}
							/>
						</Field>
					</div>
					<Field
						label="Kata sandi"
						id="password"
						hint="Minimal 12 karakter. Kalimat panjang lebih mudah diingat."
						error={errors.password}
					>
						<Input
							id="password"
							type="password"
							bind:value={admin.password}
							autocomplete="new-password"
							invalid={!!errors.password}
						/>
					</Field>
					<Field label="Ulangi kata sandi" id="password_confirm" error={errors.password_confirm}>
						<Input
							id="password_confirm"
							type="password"
							bind:value={admin.password_confirm}
							autocomplete="new-password"
							invalid={!!errors.password_confirm}
						/>
					</Field>
				</div>
			</Card>
		{:else}
			<Card
				title="Registri dan statistik"
				description="Semua pilihan mati sampai Anda mencentangnya. Data pasien, NIK, nama pegawai, diagnosis, resep, tagihan dan alamat IP tidak pernah dikirim. Pilihan bisa diubah kapan saja di Pengaturan."
			>
				<div class="grid gap-4">
					{#each options as o (o.key)}
						<label
							class="flex gap-3 rounded-md border p-3 {o.key === 'public_listing' &&
							!telemetry.register_facility
								? 'opacity-50'
								: ''}"
						>
							<Checkbox
								class="mt-0.5"
								bind:checked={telemetry[o.key]}
								disabled={o.key === 'public_listing' && !telemetry.register_facility}
							/>
							<span class="grid gap-1">
								<span class="font-medium">{o.title}</span><span
									class="text-sm text-muted-foreground"
								>
									{o.text}
								</span>
							</span>
						</label>
					{/each}
					{#if telemetry.register_facility}
						<Field
							label="Email kontak admin (opsional)"
							id="contact_email"
							hint="Hanya untuk kabar pembaruan dan registri."
						>
							<Input id="contact_email" type="email" bind:value={telemetry.contact_email} />
						</Field>
					{/if}
					<div>
						<Button variant="outline" onclick={showPreview}>{t('action.preview')}</Button>
					</div>
					{#if preview}
						{#if preview.kill_switch_active}
							<Alert>Server memakai ROSELA_TELEMETRY=off, jadi tidak ada data yang dikirim.</Alert>
						{:else if !preview.update_check && !preview.facility_registration && !preview.basic_stats}
							<Alert>Dengan pilihan ini tidak ada data yang dikirim.</Alert>
						{/if}
						<pre class="max-h-80 overflow-auto rounded-md bg-muted p-3 text-xs">{JSON.stringify(
								preview,
								null,
								2
							)}</pre>
					{/if}
				</div>
			</Card>
		{/if}

		<div class="flex justify-between">
			<Button variant="ghost" disabled={step === 0} onclick={() => (step -= 1)}>
				{t('action.back')}
			</Button>
			{#if step < steps.length - 1}
				<Button onclick={next}>{t('action.next')}</Button>
			{:else}
				<Button onclick={finish} loading={busy}>Selesaikan pemasangan</Button>
			{/if}
		</div>
	</div>
</main>
