<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The patient portal: activation with the code from the registration
     desk, sign-in with the medical record number, and the patient's own
     visits, laboratory results, radiology reports and invoices, the
     announcements of the facility and messages to it. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatDateTime, formatRupiah, t } from '@rosela/i18n';
	import { Badge, Button, Card, Field, Input, Select, Table } from '@rosela/ui';
	import { onMount } from 'svelte';
	import { api, setCsrfToken } from '#lib/api.js';
	import Brand from '#lib/components/brand.svelte';
	import PortalMessages from '#lib/components/portal-messages.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import ThemeToggle from '#lib/components/theme-toggle.svelte';
	import { formatDate } from '#lib/format.js';

	type Tab = 'visits' | 'lab' | 'radiology' | 'invoices' | 'messages';
	let mode = $state<'login' | 'activate'>('login');
	let facilities = $state<Schemas['PortalFacility'][]>([]);
	let form = $state({ facility_id: '', mrn: '', birth_date: '', code: '', password: '' });
	let me = $state<Schemas['PortalProfile'] | null>(null);
	let tab = $state<Tab>('visits');
	let visits = $state<Schemas['PortalVisit'][]>([]);
	let lab = $state<Schemas['PortalLabOrder'][]>([]);
	let radiology = $state<Schemas['PortalRadiologyReport'][]>([]);
	let invoices = $state<Schemas['PortalInvoice'][]>([]);
	let announcements = $state<Schemas['PortalAnnouncement'][]>([]);
	let failure = $state<string | null>(null);
	let busy = $state(false);
	let ready = $state(false);

	async function loadMe() {
		const res = await api.GET('/api/v1/portal/me');
		if (res.data) {
			me = res.data;
			setCsrfToken(res.data.csrf_token);
			const [v, l, r, i, a] = await Promise.all([
				api.GET('/api/v1/portal/visits'),
				api.GET('/api/v1/portal/lab-results'),
				api.GET('/api/v1/portal/radiology-reports'),
				api.GET('/api/v1/portal/invoices'),
				api.GET('/api/v1/portal/announcements')
			]);
			visits = v.data?.items ?? [];
			lab = l.data?.items ?? [];
			radiology = r.data?.items ?? [];
			invoices = i.data?.items ?? [];
			announcements = a.data?.items ?? [];
		} else me = null;
	}

	onMount(async () => {
		const f = await api.GET('/api/v1/portal/facilities');
		facilities = f.data?.items ?? [];
		if (facilities.length > 0) form.facility_id = facilities[0].id;
		const params = new URLSearchParams(window.location.search);
		if (params.get('activate') !== null) mode = 'activate';
		await loadMe();
		ready = true;
	});

	async function submit(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const res =
			mode === 'login'
				? await api.POST('/api/v1/portal/login', {
						body: { facility_id: form.facility_id, mrn: form.mrn, password: form.password }
					})
				: await api.POST('/api/v1/portal/activate', { body: form });
		busy = false;
		if (res.data) {
			failure = null;
			form.password = '';
			form.code = '';
			await loadMe();
		} else failure = errorText(res.error);
	}

	async function logout() {
		await api.POST('/api/v1/portal/logout');
		setCsrfToken(null);
		me = null;
	}

	const tabs: { key: Tab; label: string }[] = [
		{ key: 'visits', label: 'Kunjungan' },
		{ key: 'lab', label: 'Hasil laboratorium' },
		{ key: 'radiology', label: 'Hasil radiologi' },
		{ key: 'invoices', label: 'Tagihan' },
		{ key: 'messages', label: 'Pesan' }
	];
	const flagTone = (f: string | null | undefined) =>
		!f || f === 'normal' ? 'neutral' : f.startsWith('critical') ? 'danger' : 'primary';
</script>

<svelte:head><title>Portal pasien · Rosela-SIMRS</title></svelte:head>

<main class="min-h-dvh bg-muted/40 px-4 py-8">
	<div class="mx-auto grid w-full max-w-3xl gap-6">
		<div class="flex items-center justify-between"><Brand /><ThemeToggle /></div>
		{#if !ready}
			<p class="text-sm text-muted-foreground">Memuat...</p>
		{:else if !me}
			<Card title={mode === 'login' ? 'Masuk portal pasien' : 'Aktifkan akun portal'}>
				<form class="grid gap-4" onsubmit={submit}>
					<FormError message={failure} />
					{#if facilities.length > 1}
						<Field label="Fasyankes" id="facility">
							<Select id="facility" bind:value={form.facility_id}>
								{#each facilities as f (f.id)}<option value={f.id}>{f.name}</option>{/each}
							</Select>
						</Field>
					{/if}
					<Field label="Nomor rekam medis" id="mrn">
						<Input
							id="mrn"
							placeholder="00-00-00-01"
							autocomplete="username"
							bind:value={form.mrn}
						/>
					</Field>
					{#if mode === 'activate'}
						<Field label="Tanggal lahir" id="birth">
							<Input id="birth" type="date" bind:value={form.birth_date} />
						</Field>
						<Field label="Kode aktivasi dari loket pendaftaran" id="code">
							<Input id="code" autocomplete="one-time-code" bind:value={form.code} />
						</Field>
					{/if}
					<Field label={mode === 'login' ? 'Kata sandi' : 'Kata sandi baru'} id="password">
						<Input
							id="password"
							type="password"
							autocomplete={mode === 'login' ? 'current-password' : 'new-password'}
							bind:value={form.password}
						/>
					</Field>
					<Button type="submit" loading={busy}>
						{mode === 'login' ? 'Masuk' : 'Aktifkan dan masuk'}
					</Button>
					<Button
						variant="link"
						type="button"
						class="LINK text-muted-foreground text-sm text-muted-foreground underline"
						onclick={() => {
							mode = mode === 'login' ? 'activate' : 'login';
							failure = null;
						}}
					>
						{mode === 'login'
							? 'Punya kode aktivasi atau lupa kata sandi?'
							: 'Sudah punya kata sandi? Masuk'}
					</Button>
					{#if mode === 'activate'}
						<p class="text-xs text-muted-foreground">
							Lupa kata sandi? Minta kode aktivasi baru di loket pendaftaran dengan membawa kartu
							identitas.
						</p>
					{/if}
				</form>
			</Card>
		{:else}
			<div class="flex flex-wrap items-end justify-between gap-3">
				<div>
					<h1 class="text-2xl font-extrabold">{me.full_name}</h1>
					<p class="text-sm text-muted-foreground">
						No. RM {me.mrn} · lahir {formatDate(me.birth_date)} · {me.facility_name}
					</p>
				</div>
				<Button variant="outline" size="sm" onclick={logout}>Keluar</Button>
			</div>
			{#each announcements as a (a.id)}
				<Card title={a.title} description={formatDate(a.starts_on)}>
					<p class="text-sm whitespace-pre-line">{a.body}</p>
				</Card>
			{/each}
			<div class="flex flex-wrap gap-1.5">
				{#each tabs as x (x.key)}
					<Button
						size="sm"
						variant={tab === x.key ? 'default' : 'outline'}
						onclick={() => (tab = x.key)}
					>
						{x.label}
					</Button>
				{/each}
			</div>
			{#if tab === 'visits'}
				<Card title="Riwayat kunjungan">
					<ul class="grid gap-2 text-sm">
						{#each visits as v (v.id)}
							<li class="border-b pb-2 last:border-0">
								<strong>{formatDate(v.visit_date)}</strong> · {v.unit_name}
								{v.practitioner_name ? `· ${v.practitioner_name}` : ''}
								<Badge tone="neutral">{t(`visit.status.${v.status}`)}</Badge>
								<span class="block text-xs text-muted-foreground">{t(`payer.${v.payer}`)}</span>
								{#each v.diagnoses as d (d)}<span class="block">{d}</span>{/each}
							</li>
						{:else}
							<li class="text-muted-foreground">Belum ada kunjungan.</li>
						{/each}
					</ul>
				</Card>
			{:else if tab === 'lab'}
				{#each lab as o (o.number)}
					<Card title="{o.number} · {formatDateTime(o.validated_at)}">
						<Table.Root class="w-full text-sm">
							<Table.Header class="text-left text-xs text-muted-foreground">
								<Table.Row>
									<Table.Head class="py-1">Pemeriksaan</Table.Head>
									<Table.Head class="py-1">Hasil</Table.Head>
									<Table.Head class="py-1">Nilai rujukan</Table.Head>
								</Table.Row>
							</Table.Header>
							<Table.Body>
								{#each o.items as i (i.test_name)}
									<Table.Row class="border-t">
										<Table.Cell class="py-1">{i.test_name}</Table.Cell>
										<Table.Cell class="py-1">
											{i.value ?? '-'}
											{i.unit ?? ''}
											{#if i.flag && i.flag !== 'normal'}
												<Badge tone={flagTone(i.flag)}>{t(`lab.flag.${i.flag}`)}</Badge>
											{/if}
										</Table.Cell>
										<Table.Cell class="py-1 text-muted-foreground">{i.reference ?? '-'}</Table.Cell>
									</Table.Row>
								{/each}
							</Table.Body>
						</Table.Root>
						{#if o.conclusion}<p class="mt-2 text-sm">Kesimpulan: {o.conclusion}</p>{/if}
					</Card>
				{:else}
					<p class="text-sm text-muted-foreground">Belum ada hasil laboratorium yang divalidasi.</p>
				{/each}
			{:else if tab === 'radiology'}
				{#each radiology as r (r.number)}
					<Card title="{r.exam_name} · {formatDateTime(r.reported_at)}">
						<div class="grid gap-2 text-sm">
							<p class="text-xs text-muted-foreground">{r.number} · {r.modality}</p>
							<p><strong>Temuan</strong><br />{r.findings}</p>
							<p><strong>Kesan</strong><br />{r.impression}</p>
						</div>
					</Card>
				{:else}
					<p class="text-sm text-muted-foreground">Belum ada hasil radiologi.</p>
				{/each}
			{:else if tab === 'messages'}
				<PortalMessages />
			{:else}
				<Card title="Tagihan">
					<ul class="grid gap-2 text-sm">
						{#each invoices as i (i.number)}
							<li class="flex items-center justify-between gap-2 border-b pb-2 last:border-0">
								<span>
									<strong>{i.number}</strong> · {formatDate(i.visit_date)} · {i.unit_name}
									<Badge tone={i.status === 'paid' ? 'success' : 'primary'}>
										{t(`invoice.status.${i.status}`)}
									</Badge>
								</span>
								<span class="tabular-nums">{formatRupiah(i.total)}</span>
							</li>
						{:else}
							<li class="text-muted-foreground">Belum ada tagihan.</li>
						{/each}
					</ul>
				</Card>
			{/if}
			<p class="text-xs text-muted-foreground">
				Hasil di portal ini sama dengan yang tercatat di rumah sakit. Tanyakan artinya kepada dokter
				Anda.
			</p>
		{/if}
	</div>
</main>
