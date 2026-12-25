<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- BPJS VClaim settings of the facility: the gateway, the credentials
     BPJS gave the facility, its PPK code, and the BPJS codes of each
     polyclinic and doctor. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatDateTime, t } from '@rosela/i18n';
	import { Badge, Button, Card, Field, Input, Select } from '@rosela/ui';
	import { onMount } from 'svelte';
	import { api } from '#lib/api.js';
	import AplicaresCard from '#lib/components/aplicares-card.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import { session } from '#lib/session.svelte.js';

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
	let codes = $state<Record<string, string>>({});
	let antrean = $state<Schemas['AntreanSettings'] | null>(null);
	let antreanForm = $state({
		enabled: false,
		antrean_url: '',
		user_key: '',
		ws_username: '',
		ws_password: ''
	});
	let antreanSaved = $state(false);
	let failure = $state<string | null>(null);
	let saved = $state(false);
	let busy = $state(false);

	function take(m: Schemas['BpjsMappings']) {
		mappings = m;
		codes = Object.fromEntries([...m.units, ...m.doctors].map((x) => [x.id, x.code ?? '']));
	}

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
			form = {
				enabled: s.data.enabled,
				environment: s.data.environment ?? 'development',
				vclaim_url: s.data.vclaim_url,
				cons_id: s.data.cons_id,
				ppk_code: s.data.ppk_code,
				secret: '',
				user_key: ''
			};
		} else failure = errorText(s.error);
		if (m.data) take(m.data);
		await loadAntrean();
	});

	async function loadAntrean() {
		const { data } = await api.GET('/api/v1/facilities/{facility_id}/bpjs/antrean', {
			params: { path: { facility_id } }
		});
		if (data) {
			antrean = data;
			antreanForm = {
				enabled: data.enabled,
				antrean_url: data.antrean_url ?? '',
				user_key: '',
				ws_username: data.ws_username ?? '',
				ws_password: ''
			};
		}
	}

	async function saveAntrean(e: SubmitEvent) {
		e.preventDefault();
		antreanSaved = false;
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
		if (data) {
			failure = null;
			antreanSaved = true;
			await loadAntrean();
		} else failure = errorText(error);
	}

	async function save(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		saved = false;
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
			form.secret = '';
			form.user_key = '';
			failure = null;
			saved = true;
		} else failure = errorText(error);
	}

	async function saveUnit(id: string) {
		const { data, error } = await api.PUT('/api/v1/facilities/{facility_id}/bpjs/units/{unit_id}', {
			params: { path: { facility_id, unit_id: id } },
			body: { code: codes[id] || null }
		});
		if (data) {
			failure = null;
			take(data);
		} else failure = errorText(error);
	}

	async function saveDoctor(id: string) {
		const { data, error } = await api.PUT(
			'/api/v1/facilities/{facility_id}/bpjs/doctors/{employee_id}',
			{ params: { path: { facility_id, employee_id: id } }, body: { code: codes[id] || null } }
		);
		if (data) {
			failure = null;
			take(data);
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

<FormError message={failure} />

<Card title="Koneksi VClaim">
	<form class="grid gap-3" onsubmit={save}>
		<label class="flex items-center gap-2 text-sm">
			<input type="checkbox" bind:checked={form.enabled} />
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
		<div class="flex items-center gap-3">
			<Button type="submit" loading={busy}>{t('action.save')}</Button>
			{#if saved}<Badge tone="success">Tersimpan</Badge>{/if}
			{#if current?.updated_at}
				<span class="text-xs text-muted-foreground">
					Diubah {formatDateTime(current.updated_at)}
				</span>
			{/if}
		</div>
	</form>
</Card>

{#if antrean?.available}
	<Card
		title="Antrean Online Mobile JKN"
		description="Rosela melaporkan antrean pasien JKN ke BPJS sesudah SEP dibuat, dan Mobile JKN memakai layanan Rosela untuk mengambil antrean."
	>
		<form class="grid gap-3" onsubmit={saveAntrean}>
			<label class="flex items-center gap-2 text-sm">
				<input type="checkbox" bind:checked={antreanForm.enabled} />
				Aktifkan antrean online
			</label>
			<div class="grid gap-3 sm:grid-cols-2">
				<Field label="Alamat Antrean BPJS" id="antrean-url">
					<Input id="antrean-url" bind:value={antreanForm.antrean_url} placeholder="https://" />
				</Field>
				<Field
					label={antrean.has_user_key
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
					label={antrean.has_ws_password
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
			<p class="text-sm text-muted-foreground">
				Daftarkan ke BPJS alamat server ini diikuti <code class="font-mono">{antrean.ws_path}</code>
				bersama username dan password layanan di atas.
			</p>
			<div class="flex items-center gap-3">
				<Button type="submit">{t('action.save')}</Button>
				{#if antreanSaved}<Badge tone="success">Tersimpan</Badge>{/if}
			</div>
		</form>
	</Card>
{/if}

{#if current?.configured}
	<AplicaresCard facilityId={facility_id} />
{/if}

<div class="grid gap-4 lg:grid-cols-2">
	<Card title="Kode poli BPJS" description="Poli dan IGD yang melayani pasien BPJS.">
		<ul class="grid gap-2">
			{#each mappings.units as u (u.id)}
				<li class="flex items-end gap-2">
					<Field label={u.name} id={`poli-${u.id}`}>
						<Input id={`poli-${u.id}`} bind:value={codes[u.id]} placeholder="INT" />
					</Field>
					<Button size="sm" variant="outline" onclick={() => saveUnit(u.id)}>Simpan</Button>
				</li>
			{:else}
				<li class="text-sm text-muted-foreground">Belum ada poli atau IGD.</li>
			{/each}
		</ul>
	</Card>
	<Card title="Kode DPJP BPJS" description="Kode dokter dari referensi DPJP VClaim.">
		<ul class="grid gap-2">
			{#each mappings.doctors as d (d.id)}
				<li class="flex items-end gap-2">
					<Field label={d.name} id={`dpjp-${d.id}`}>
						<Input id={`dpjp-${d.id}`} inputmode="numeric" bind:value={codes[d.id]} />
					</Field>
					<Button size="sm" variant="outline" onclick={() => saveDoctor(d.id)}>Simpan</Button>
				</li>
			{:else}
				<li class="text-sm text-muted-foreground">Belum ada dokter.</li>
			{/each}
		</ul>
	</Card>
</div>
