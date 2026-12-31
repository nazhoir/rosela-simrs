<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Settings > FHIR access: outside parties (a referral hospital, an insurer,
     the health office) that read this facility's records through the
     read-only FHIR API. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatDateTime, t } from '@rosela/i18n';
	import { Badge, Button, Card, Checkbox, Dialog, Field, Input, Textarea } from '@rosela/ui';
	import { onMount } from 'svelte';
	import { api, serverOrigin } from '#lib/api.js';
	import ClientSecret, {
		type ClientSecret as ClientSecretValue
	} from '#lib/components/client-secret.svelte';
	import FormActions from '#lib/components/form-actions.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import { desktop } from '#lib/desktop.js';
	import { toggle } from '#lib/forms.js';
	import { session } from '#lib/session.svelte.js';

	const facility_id = session.facilityId!;
	const types = [
		{ key: 'Patient', label: 'Patient (identitas pasien)' },
		{ key: 'Encounter', label: 'Encounter (kunjungan dan rawat inap)' },
		{ key: 'Condition', label: 'Condition (diagnosis ICD-10)' },
		{ key: 'Observation', label: 'Observation (hasil laboratorium)' },
		{ key: 'DiagnosticReport', label: 'DiagnosticReport (laporan laboratorium dan radiologi)' }
	] as const;

	let clients = $state<Schemas['FhirClient'][]>([]);
	let failure = $state<string | null>(null);
	let busy = $state(false);
	let adding = $state(false);
	let secret = $state<ClientSecretValue | null>(null);
	let editing = $state<string | null>(null);
	let form = $state({
		client_id: '',
		name: '',
		purpose: '',
		resource_types: [] as string[],
		include_contact: false
	});
	let edit = $state({
		name: '',
		purpose: '',
		resource_types: [] as string[],
		include_contact: false,
		is_active: true
	});
	const base = `${serverOrigin()}/fhir/r4`;

	async function load() {
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/fhir/clients', {
			params: { path: { facility_id } }
		});
		if (data) clients = data.items;
		else failure = errorText(error);
	}
	onMount(load);

	function start() {
		failure = null;
		form = { client_id: '', name: '', purpose: '', resource_types: [], include_contact: false };
		adding = true;
	}

	async function create(e: SubmitEvent) {
		e.preventDefault();
		failure = null;
		busy = true;
		const { data, error } = await api.POST('/api/v1/facilities/{facility_id}/fhir/clients', {
			params: { path: { facility_id } },
			body: form
		});
		busy = false;
		if (!data) {
			failure = errorText(error);
			return;
		}
		secret = { client_id: data.client.client_id, secret: data.client_secret };
		adding = false;
		await load();
	}

	function startEdit(c: Schemas['FhirClient']) {
		failure = null;
		editing = c.id;
		edit = {
			name: c.name,
			purpose: c.purpose,
			resource_types: [...c.resource_types],
			include_contact: c.include_contact,
			is_active: c.is_active
		};
	}

	async function save(e: SubmitEvent) {
		e.preventDefault();
		if (!editing) return;
		failure = null;
		busy = true;
		const { data, error } = await api.PUT(
			'/api/v1/facilities/{facility_id}/fhir/clients/{client_id}',
			{ params: { path: { facility_id, client_id: editing } }, body: edit }
		);
		busy = false;
		if (!data) {
			failure = errorText(error);
			return;
		}
		editing = null;
		await load();
	}

	async function rotate(c: Schemas['FhirClient']) {
		if (!confirm(`Buat secret baru untuk ${c.name}? Secret lama dan tokennya langsung berhenti.`))
			return;
		const { data, error } = await api.POST(
			'/api/v1/facilities/{facility_id}/fhir/clients/{client_id}/secret',
			{ params: { path: { facility_id, client_id: c.id } } }
		);
		if (data) secret = { client_id: c.client_id, secret: data.client_secret };
		else failure = errorText(error);
	}
</script>

{#snippet resourceTypes(target: { resource_types: string[] })}
	{#each types as ty (ty.key)}
		<label class="flex items-center gap-2 text-sm">
			<Checkbox
				checked={target.resource_types.includes(ty.key)}
				onchange={(e) => {
					target.resource_types = toggle(target.resource_types, ty.key, e.currentTarget.checked);
				}}
			/>
			{ty.label}
		</label>
	{/each}
{/snippet}

<h1 class="text-2xl font-extrabold">{t('nav.fhir_clients')}</h1>
<p class="text-sm text-muted-foreground">
	Pihak luar (RS rujukan, asuransi, dinas kesehatan) bisa membaca rekam medis {session.facility
		?.facility.name} lewat FHIR R4, hanya baca, dengan token OAuth 2.0 client credentials. Pencarian selalu
	menyebut pasien atau kunjungan, dan setiap pembacaan tercatat di log audit. Alamat:
	<code>{base}</code>
	{#if desktop.isLocal}
		Di mode satu PC, alamat ini hanya bisa dibuka dari komputer ini.
	{/if}
</p>

<ClientSecret
	bind:value={secret}
	advice="Serahkan lewat jalur aman dan simpan sekarang, karena tidak akan ditampilkan lagi:"
/>
<FormError message={adding || editing ? null : failure} />

<Card title="Pihak terdaftar">
	{#snippet actions()}
		<Button size="sm" onclick={start}>Daftarkan pihak luar</Button>
	{/snippet}
	{#if clients.length === 0}
		<p class="text-sm text-muted-foreground">Belum ada pihak luar.</p>
	{/if}
	<div class="grid gap-3">
		{#each clients as c (c.id)}
			<div class="rounded-md border p-3">
				<div class="flex flex-wrap items-center gap-2">
					<span class="font-medium">{c.name}</span>
					<code class="text-sm">{c.client_id}</code>
					{#if !c.is_active}<Badge tone="danger">Nonaktif</Badge>{/if}
					<span class="ml-auto text-xs text-muted-foreground">
						{c.last_used_at
							? `Terakhir dipakai ${formatDateTime(c.last_used_at)}`
							: 'Belum dipakai'}
					</span>
				</div>
				<p class="mt-1 text-sm">{c.purpose}</p>
				<div class="mt-2 flex flex-wrap gap-1">
					{#each c.resource_types as r (r)}<Badge>{r}</Badge>{/each}
					{#if c.include_contact}<Badge tone="primary">Telepon dan alamat</Badge>{/if}
				</div>
				<div class="mt-2 flex gap-2">
					<Button variant="outline" onclick={() => startEdit(c)}>Ubah</Button>
					<Button variant="outline" onclick={() => rotate(c)}>Buat secret baru</Button>
				</div>
			</div>
		{/each}
	</div>
</Card>

<Dialog
	bind:open={adding}
	title="Daftarkan pihak luar"
	error={failure}
	onclose={() => (failure = null)}
>
	<form class="grid gap-3" onsubmit={create}>
		<Field label="Client ID (huruf kecil, angka, tanda hubung)" id="client_id">
			<Input id="client_id" bind:value={form.client_id} placeholder="rs-rujukan" />
		</Field>
		<Field label="Nama pihak" id="name"><Input id="name" bind:value={form.name} /></Field>
		<Field label="Tujuan pemakaian data" id="purpose">
			<Textarea id="purpose" rows={2} bind:value={form.purpose} />
		</Field>
		<div class="grid gap-1">
			<span class="text-sm font-medium">Data yang boleh dibaca</span>
			{@render resourceTypes(form)}
		</div>
		<label class="flex items-start gap-2 text-sm">
			<Checkbox class="mt-0.5" bind:checked={form.include_contact} />
			<span>
				Sertakan telepon dan alamat pasien. Biarkan tidak dicentang bila pihak ini cukup tahu
				identitas pasien.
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
		<Field label="Tujuan" id="edit-purpose">
			<Textarea id="edit-purpose" rows={2} bind:value={edit.purpose} />
		</Field>
		<div class="grid gap-1">
			{@render resourceTypes(edit)}
		</div>
		<label class="flex items-center gap-2 text-sm">
			<Checkbox bind:checked={edit.include_contact} /> Sertakan telepon dan alamat pasien
		</label>
		<label class="flex items-center gap-2 text-sm">
			<Checkbox bind:checked={edit.is_active} /> Aktif
		</label>
		<p class="text-xs text-muted-foreground">
			Menyimpan perubahan mengakhiri token yang sedang berlaku; pihak ini meminta token baru.
		</p>
		<FormActions loading={busy} oncancel={() => (editing = null)} />
	</form>
</Dialog>
