<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- BPJS VClaim settings of the facility: the gateway, the credentials
     BPJS gave the facility, its PPK code, and the BPJS codes of each
     polyclinic and doctor. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatDateTime, t } from '@rosela/i18n';
	import {
		Badge,
		Button,
		Card,
		Checkbox,
		DataTable,
		Dialog,
		Field,
		Input,
		Select,
		Table
	} from '@rosela/ui';
	import { onMount } from 'svelte';
	import { api } from '#lib/api.js';
	import AplicaresCard from '#lib/components/aplicares-card.svelte';
	import FormActions from '#lib/components/form-actions.svelte';
	import Facts from '#lib/components/facts.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import { session } from '#lib/session.svelte.js';
	import Services from './services.svelte';

	const facility_id = session.facilityId!;
	let current = $state<Schemas['BpjsSettings'] | null>(null);
	let form = $state({
		enabled: false,
		environment: 'development' as Schemas['BpjsEnvironment'],
		vclaim_url: '',
		cons_id: '',
		ppk_code: '',
		secret: '',
		user_key: ''
	});
	let mappings = $state<Schemas['BpjsMappings']>({ units: [], doctors: [] });
	let antrean = $state<Schemas['AntreanSettings'] | null>(null);
	let antreanForm = $state({
		enabled: false,
		antrean_url: '',
		user_key: '',
		ws_username: '',
		ws_password: ''
	});
	let failure = $state<string | null>(null);
	let notice = $state<string | null>(null);
	let busy = $state(false);
	let dialog = $state<'vclaim' | 'antrean' | null>(null);
	/** The polyclinic or doctor whose BPJS code is being changed. */
	let mapping = $state<{ kind: 'unit' | 'doctor'; id: string; name: string; code: string } | null>(
		null
	);

	onMount(async () => {
		const [s, m] = await Promise.all([
			api.GET('/api/v1/facilities/{facility_id}/bpjs/settings', {
				params: { path: { facility_id } }
			}),
			api.GET('/api/v1/facilities/{facility_id}/bpjs/mappings', {
				params: { path: { facility_id } }
			})
		]);
		if (s.data) {
			current = s.data;
		} else failure = errorText(s.error);
		if (m.data) mappings = m.data;
		await loadAntrean();
	});

	async function loadAntrean() {
		const { data } = await api.GET('/api/v1/facilities/{facility_id}/bpjs/antrean', {
			params: { path: { facility_id } }
		});
		if (data) antrean = data;
	}

	function openVclaim() {
		if (!current) return;
		failure = null;
		notice = null;
		form = {
			enabled: current.enabled,
			environment: current.environment ?? 'development',
			vclaim_url: current.vclaim_url,
			cons_id: current.cons_id,
			ppk_code: current.ppk_code,
			secret: '',
			user_key: ''
		};
		dialog = 'vclaim';
	}

	function openAntrean() {
		if (!antrean) return;
		failure = null;
		notice = null;
		antreanForm = {
			enabled: antrean.enabled,
			antrean_url: antrean.antrean_url ?? '',
			user_key: '',
			ws_username: antrean.ws_username ?? '',
			ws_password: ''
		};
		dialog = 'antrean';
	}

	async function saveAntrean(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const { data, error } = await api.PUT('/api/v1/facilities/{facility_id}/bpjs/antrean', {
			params: { path: { facility_id } },
			body: {
				enabled: antreanForm.enabled,
				antrean_url: antreanForm.antrean_url || undefined,
				user_key: antreanForm.user_key || undefined,
				ws_username: antreanForm.ws_username || undefined,
				ws_password: antreanForm.ws_password || undefined
			}
		});
		busy = false;
		if (data) {
			failure = null;
			dialog = null;
			notice = 'Pengaturan antrean online tersimpan.';
			await loadAntrean();
		} else failure = errorText(error);
	}

	async function save(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const { data, error } = await api.PUT('/api/v1/facilities/{facility_id}/bpjs/settings', {
			params: { path: { facility_id } },
			body: {
				...form,
				secret: form.secret || undefined,
				user_key: form.user_key || undefined
			}
		});
		busy = false;
		if (data) {
			current = data;
			failure = null;
			dialog = null;
			notice = 'Pengaturan VClaim tersimpan.';
		} else failure = errorText(error);
	}

	function openMapping(kind: 'unit' | 'doctor', x: Schemas['BpjsMapping']) {
		failure = null;
		notice = null;
		mapping = { kind, id: x.id, name: x.name, code: x.code ?? '' };
	}

	async function saveMapping(e: SubmitEvent) {
		e.preventDefault();
		if (!mapping) return;
		busy = true;
		const body = { code: mapping.code.trim() || null };
		const { data, error } =
			mapping.kind === 'unit'
				? await api.PUT('/api/v1/facilities/{facility_id}/bpjs/units/{unit_id}', {
						params: { path: { facility_id, unit_id: mapping.id } },
						body
					})
				: await api.PUT('/api/v1/facilities/{facility_id}/bpjs/doctors/{employee_id}', {
						params: { path: { facility_id, employee_id: mapping.id } },
						body
					});
		busy = false;
		if (data) {
			failure = null;
			mapping = null;
			mappings = data;
			notice = 'Kode BPJS tersimpan.';
		} else failure = errorText(error);
	}
</script>

<div>
	<h1 class="text-2xl font-extrabold">{t('nav.bpjs')}</h1>
	<p class="text-sm text-muted-foreground">
		Kredensial dan alamat VClaim diberikan BPJS kepada faskes. Uji dulu di lingkungan development
		BPJS sebelum memakai production.
	</p>
</div>

<FormError message={dialog || mapping ? null : failure} />
{#if notice}<p class="text-sm text-success" role="status">{notice}</p>{/if}

{#if current}
	<Card title="Koneksi VClaim">
		{#snippet actions()}
			<div class="flex items-center gap-3">
				<Badge tone={current?.enabled ? 'success' : 'neutral'}>
					{current?.enabled ? 'Aktif' : 'Nonaktif'}
				</Badge>
				<Button size="sm" variant="outline" onclick={openVclaim}>Ubah pengaturan</Button>
			</div>
		{/snippet}
		<Facts
			items={[
				['Lingkungan', current.environment === 'production' ? 'Production' : 'Development'],
				['Alamat VClaim', current.vclaim_url],
				['Cons ID', current.cons_id],
				['Kode PPK faskes', current.ppk_code],
				['Secret key', current.has_secret ? 'Tersimpan' : null],
				['User key', current.has_user_key ? 'Tersimpan' : null]
			]}
		/>
		{#if current.updated_at}
			<p class="mt-3 text-xs text-muted-foreground">Diubah {formatDateTime(current.updated_at)}</p>
		{/if}
	</Card>
{/if}

{#if antrean?.available}
	<Card
		title="Antrean Online Mobile JKN"
		description="Rosela melaporkan antrean pasien JKN ke BPJS sesudah SEP dibuat, dan Mobile JKN memakai layanan Rosela untuk mengambil antrean."
	>
		{#snippet actions()}
			<div class="flex items-center gap-3">
				<Badge tone={antrean?.enabled ? 'success' : 'neutral'}>
					{antrean?.enabled ? 'Aktif' : 'Nonaktif'}
				</Badge>
				<Button size="sm" variant="outline" onclick={openAntrean}>Ubah pengaturan</Button>
			</div>
		{/snippet}
		<Facts
			items={[
				['Alamat Antrean BPJS', antrean.antrean_url],
				['User key Antrean', antrean.has_user_key ? 'Tersimpan' : null],
				['Username layanan untuk Mobile JKN', antrean.ws_username],
				['Password layanan', antrean.has_ws_password ? 'Tersimpan' : null]
			]}
		/>
		<p class="mt-3 text-sm text-muted-foreground">
			Daftarkan ke BPJS alamat server ini diikuti <code class="font-mono">{antrean.ws_path}</code>
			bersama username dan password layanan ini.
		</p>
	</Card>
{/if}

{#if current?.configured}
	<AplicaresCard facilityId={facility_id} />
{/if}

<Services />

{#snippet codeTable(kind: 'unit' | 'doctor', rows: Schemas['BpjsMapping'][], empty: string)}
	<DataTable columns={['Nama', 'Kode BPJS', '']} {rows} {empty}>
		{#snippet row(x)}
			<Table.Cell class="px-3 py-2">{x.name}</Table.Cell>
			<Table.Cell class="px-3 py-2 {x.code ? 'font-mono' : 'text-muted-foreground'}">
				{x.code ?? 'Belum diisi'}
			</Table.Cell>
			<Table.Cell class="px-3 py-2 text-right">
				<Button size="sm" variant="ghost" onclick={() => openMapping(kind, x)}>Ubah</Button>
			</Table.Cell>
		{/snippet}
	</DataTable>
{/snippet}

<div class="grid gap-4 lg:grid-cols-2">
	<Card title="Kode poli BPJS" description="Poli dan IGD yang melayani pasien BPJS.">
		{@render codeTable('unit', mappings.units, 'Belum ada poli atau IGD.')}
	</Card>
	<Card title="Kode DPJP BPJS" description="Kode dokter dari referensi DPJP VClaim.">
		{@render codeTable('doctor', mappings.doctors, 'Belum ada dokter.')}
	</Card>
</div>

<Dialog
	title="Koneksi VClaim"
	open={dialog === 'vclaim'}
	onclose={() => {
		dialog = null;
		failure = null;
	}}
	error={failure}
>
	<form class="grid gap-3" onsubmit={save}>
		<label class="flex items-center gap-2 text-sm">
			<Checkbox bind:checked={form.enabled} />
			Aktifkan BPJS VClaim
		</label>
		<div class="grid gap-3 sm:grid-cols-2">
			<Field label="Lingkungan" id="env">
				<Select id="env" bind:value={form.environment}>
					<option value="development">Development</option>
					<option value="production">Production</option>
				</Select>
			</Field>
			<Field label="Alamat VClaim" id="url">
				<Input id="url" bind:value={form.vclaim_url} placeholder="https://" />
			</Field>
			<Field label="Cons ID" id="cons">
				<Input id="cons" bind:value={form.cons_id} autocomplete="off" />
			</Field>
			<Field label="Kode PPK faskes" id="ppk">
				<Input id="ppk" bind:value={form.ppk_code} autocomplete="off" />
			</Field>
			<Field
				label={current?.has_secret ? 'Secret key (kosongkan jika tidak diganti)' : 'Secret key'}
				id="secret"
			>
				<Input id="secret" type="password" bind:value={form.secret} autocomplete="off" />
			</Field>
			<Field
				label={current?.has_user_key ? 'User key (kosongkan jika tidak diganti)' : 'User key'}
				id="user-key"
			>
				<Input id="user-key" type="password" bind:value={form.user_key} autocomplete="off" />
			</Field>
		</div>
		<FormActions loading={busy} oncancel={() => (dialog = null)} />
	</form>
</Dialog>

<Dialog
	title="Antrean Online Mobile JKN"
	open={dialog === 'antrean'}
	onclose={() => {
		dialog = null;
		failure = null;
	}}
	error={failure}
>
	<form class="grid gap-3" onsubmit={saveAntrean}>
		<label class="flex items-center gap-2 text-sm">
			<Checkbox bind:checked={antreanForm.enabled} />
			Aktifkan antrean online
		</label>
		<div class="grid gap-3 sm:grid-cols-2">
			<Field label="Alamat Antrean BPJS" id="antrean-url">
				<Input id="antrean-url" bind:value={antreanForm.antrean_url} placeholder="https://" />
			</Field>
			<Field
				label={antrean?.has_user_key
					? 'User key Antrean (kosongkan jika tidak diganti)'
					: 'User key Antrean'}
				id="antrean-key"
			>
				<Input
					id="antrean-key"
					type="password"
					bind:value={antreanForm.user_key}
					autocomplete="off"
				/>
			</Field>
			<Field label="Username layanan untuk Mobile JKN" id="ws-user">
				<Input id="ws-user" bind:value={antreanForm.ws_username} autocomplete="off" />
			</Field>
			<Field
				label={antrean?.has_ws_password
					? 'Password layanan (kosongkan jika tidak diganti)'
					: 'Password layanan (paling sedikit 12 karakter)'}
				id="ws-password"
			>
				<Input
					id="ws-password"
					type="password"
					bind:value={antreanForm.ws_password}
					autocomplete="new-password"
				/>
			</Field>
		</div>
		<FormActions loading={busy} oncancel={() => (dialog = null)} />
	</form>
</Dialog>

<Dialog
	title="Kode BPJS {mapping?.name ?? ''}"
	size="sm"
	open={!!mapping}
	onclose={() => {
		mapping = null;
		failure = null;
	}}
	error={failure}
>
	{#if mapping}
		<form class="grid gap-4" onsubmit={saveMapping}>
			<Field
				label={mapping.kind === 'unit' ? 'Kode poli' : 'Kode DPJP'}
				id="bpjs-code"
				hint="Kosongkan untuk menghapus kode."
			>
				<Input
					id="bpjs-code"
					bind:value={mapping.code}
					placeholder={mapping.kind === 'unit' ? 'INT' : ''}
				/>
			</Field>
			<FormActions loading={busy} oncancel={() => (mapping = null)} />
		</form>
	{/if}
</Dialog>
