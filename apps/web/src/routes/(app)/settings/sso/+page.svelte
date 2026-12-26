<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Settings > SSO applications: the hospital's other applications that sign
     their users in with a Rosela account. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatDateTime, t } from '@rosela/i18n';
	import { Alert, Badge, Button, Card, Checkbox, Dialog, Field, Input, Textarea } from '@rosela/ui';
	import { onMount } from 'svelte';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import FormError from '#lib/components/form-error.svelte';

	let clients = $state<Schemas['SsoClient'][]>([]);
	let failure = $state<string | null>(null);
	let busy = $state(false);
	let adding = $state(false);
	let secret = $state<{ client_id: string; secret: string } | null>(null);
	let editing = $state<string | null>(null);
	let form = $state({
		client_id: '',
		name: '',
		redirect_uris: '',
		confidential: true,
		first_party: true
	});
	let edit = $state({ name: '', redirect_uris: '', is_active: true, first_party: true });

	const lines = (s: string) =>
		s
			.split('\n')
			.map((l) => l.trim())
			.filter(Boolean);
	const origin = typeof window === 'undefined' ? '' : window.location.origin;

	async function load() {
		const { data, error } = await api.GET('/api/v1/sso/clients');
		if (data) clients = data.items;
		else failure = errorText(error);
	}
	onMount(load);

	function start() {
		failure = null;
		form = { client_id: '', name: '', redirect_uris: '', confidential: true, first_party: true };
		adding = true;
	}

	async function create(e: SubmitEvent) {
		e.preventDefault();
		failure = null;
		busy = true;
		const { data, error } = await api.POST('/api/v1/sso/clients', {
			body: { ...form, redirect_uris: lines(form.redirect_uris) }
		});
		busy = false;
		if (!data) {
			failure = errorText(error);
			return;
		}
		if (data.client_secret)
			secret = { client_id: data.client.client_id, secret: data.client_secret };
		adding = false;
		await load();
	}

	function startEdit(c: Schemas['SsoClient']) {
		failure = null;
		editing = c.id;
		edit = {
			name: c.name,
			redirect_uris: c.redirect_uris.join('\n'),
			is_active: c.is_active,
			first_party: c.first_party
		};
	}

	async function save(e: SubmitEvent) {
		e.preventDefault();
		if (!editing) return;
		failure = null;
		busy = true;
		const { data, error } = await api.PUT('/api/v1/sso/clients/{client_id}', {
			params: { path: { client_id: editing } },
			body: { ...edit, redirect_uris: lines(edit.redirect_uris) }
		});
		busy = false;
		if (!data) {
			failure = errorText(error);
			return;
		}
		editing = null;
		await load();
	}

	async function rotate(c: Schemas['SsoClient']) {
		if (!confirm(`Buat secret baru untuk ${c.name}? Secret lama langsung tidak berlaku.`)) return;
		const { data, error } = await api.POST('/api/v1/sso/clients/{client_id}/secret', {
			params: { path: { client_id: c.id } }
		});
		if (data?.client_secret) secret = { client_id: c.client_id, secret: data.client_secret };
		else failure = errorText(error);
	}
</script>

<h1 class="text-2xl font-extrabold">{t('nav.sso_clients')}</h1>
<p class="text-sm text-muted-foreground">
	Aplikasi lain di rumah sakit (LIS, PACS, aplikasi internal) bisa memakai akun Rosela untuk masuk
	lewat OpenID Connect. Alamat discovery:
	<code>{origin}/.well-known/openid-configuration</code>
</p>

{#if secret}
	<Alert tone="success">
		Client secret untuk <b>{secret.client_id}</b>. Simpan sekarang, karena tidak akan ditampilkan
		lagi:
		<code class="mt-2 block break-all rounded bg-muted p-2">{secret.secret}</code>
		<Button class="mt-2" variant="outline" onclick={() => (secret = null)}>Sudah disimpan</Button>
	</Alert>
{/if}
<FormError message={adding || editing ? null : failure} />

<Card title="Aplikasi terdaftar">
	{#snippet actions()}
		<Button size="sm" onclick={start}>Daftarkan aplikasi</Button>
	{/snippet}
	{#if clients.length === 0}
		<p class="text-sm text-muted-foreground">Belum ada aplikasi.</p>
	{/if}
	<div class="grid gap-3">
		{#each clients as c (c.id)}
			<div class="rounded-md border p-3">
				<div class="flex flex-wrap items-center gap-2">
					<span class="font-medium">{c.name}</span>
					<code class="text-sm">{c.client_id}</code>
					<Badge tone={c.confidential ? 'primary' : 'neutral'}>
						{c.confidential ? 'Dengan secret' : 'Publik (PKCE)'}
					</Badge>
					{#if !c.first_party}<Badge>Aplikasi luar, minta izin</Badge>{/if}
					{#if !c.is_active}<Badge tone="danger">Nonaktif</Badge>{/if}
					<span class="ml-auto text-xs text-muted-foreground">
						Didaftarkan {formatDateTime(c.created_at)}
					</span>
				</div>
				<ul class="mt-2 text-sm text-muted-foreground">
					{#each c.redirect_uris as u (u)}<li><code>{u}</code></li>{/each}
				</ul>
				<div class="mt-2 flex gap-2">
					<Button variant="outline" onclick={() => startEdit(c)}>Ubah</Button>
					{#if c.confidential}
						<Button variant="outline" onclick={() => rotate(c)}>Buat secret baru</Button>
					{/if}
				</div>
			</div>
		{/each}
	</div>
</Card>

<Dialog
	bind:open={adding}
	title="Daftarkan aplikasi"
	error={failure}
	onclose={() => (failure = null)}
>
	<form class="grid gap-3" onsubmit={create}>
		<Field label="Client ID (huruf kecil, angka, tanda hubung)" id="client_id">
			<Input id="client_id" bind:value={form.client_id} placeholder="lis-laboratorium" />
		</Field>
		<Field label="Nama aplikasi" id="name"><Input id="name" bind:value={form.name} /></Field>
		<Field
			label="Redirect URI (satu per baris; https, atau http hanya untuk localhost)"
			id="redirect_uris"
		>
			<Textarea id="redirect_uris" rows={3} bind:value={form.redirect_uris} />
		</Field>
		<label class="flex items-start gap-2 text-sm">
			<Checkbox class="mt-0.5" bind:checked={form.confidential} />
			<span>
				Aplikasi server dengan client secret. Hapus centang untuk aplikasi mobile atau desktop, yang
				wajib memakai PKCE.
			</span>
		</label>
		<label class="flex items-start gap-2 text-sm">
			<Checkbox class="mt-0.5" bind:checked={form.first_party} />
			<span>
				Aplikasi internal rumah sakit. Hapus centang untuk aplikasi pihak luar; penggunanya akan
				ditanya izin sebelum aplikasi mendapat nama mereka.
			</span>
		</label>
		<FormActions label="Daftarkan" loading={busy} oncancel={() => (adding = false)} />
	</form>
</Dialog>

<Dialog
	title="Ubah {edit.name}"
	open={!!editing}
	onclose={() => {
		editing = null;
		failure = null;
	}}
	error={failure}
>
	<form class="grid gap-3" onsubmit={save}>
		<Field label="Nama" id="edit-name">
			<Input id="edit-name" bind:value={edit.name} />
		</Field>
		<Field label="Redirect URI (satu per baris)" id="edit-uris">
			<Textarea id="edit-uris" rows={3} bind:value={edit.redirect_uris} />
		</Field>
		<label class="flex items-center gap-2 text-sm">
			<Checkbox bind:checked={edit.is_active} /> Aktif (menonaktifkan langsung mengakhiri token aplikasi
			ini)
		</label>
		<label class="flex items-center gap-2 text-sm">
			<Checkbox bind:checked={edit.first_party} /> Aplikasi internal rumah sakit (pengguna tidak ditanya
			izin)
		</label>
		<FormActions loading={busy} oncancel={() => (editing = null)} />
	</form>
</Dialog>
