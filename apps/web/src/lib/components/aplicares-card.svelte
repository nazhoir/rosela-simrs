<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Bed availability for BPJS (Aplicares): the gateway, the BPJS class code
     of each care class, and what BPJS was last told of each room. Rooms are
     sent by the worker whenever one of their beds changes. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatDateTime, t } from '@rosela/i18n';
	import { Badge, Button, Card, Field, Input } from '@rosela/ui';
	import { onMount } from 'svelte';
	import { api } from '#lib/api.js';
	import FormError from '#lib/components/form-error.svelte';

	let { facilityId }: { facilityId: string } = $props();
	const facility_id = $derived(facilityId);
	let current = $state<Schemas['AplicaresSettings'] | null>(null);
	let rooms = $state<Schemas['AplicaresRoom'][]>([]);
	let form = $state({ enabled: false, aplicares_url: '', user_key: '' });
	let codes = $state<Record<string, string>>({});
	let failure = $state<string | null>(null);
	let saved = $state(false);
	let busy = $state(false);
	const tone = (s: Schemas['AplicaresStatus'] | null | undefined) =>
		s === 'sent' ? 'success' : s === 'failed' ? 'danger' : 'neutral';
	const statusText: Record<Schemas['AplicaresStatus'], string> = {
		pending: 'Menunggu dikirim',
		sent: 'Terkirim',
		failed: 'Ditolak',
		deleted: 'Dihapus di BPJS'
	};

	function take(s: Schemas['AplicaresSettings']) {
		current = s;
		form = { enabled: s.enabled, aplicares_url: s.aplicares_url ?? '', user_key: '' };
		codes = Object.fromEntries(s.classes.map((c) => [c.care_class, c.code]));
	}

	async function load() {
		const [s, r] = await Promise.all([
			api.GET('/api/v1/facilities/{facility_id}/bpjs/aplicares', {
				params: { path: { facility_id } }
			}),
			api.GET('/api/v1/facilities/{facility_id}/bpjs/aplicares/rooms', {
				params: { path: { facility_id } }
			})
		]);
		if (s.data) take(s.data);
		if (r.data) rooms = r.data.items;
	}
	onMount(load);

	async function save(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		saved = false;
		const { data, error } = await api.PUT('/api/v1/facilities/{facility_id}/bpjs/aplicares', {
			params: { path: { facility_id } },
			body: {
				enabled: form.enabled,
				aplicares_url: form.aplicares_url || undefined,
				user_key: form.user_key || undefined,
				classes: (current?.classes ?? []).map((c) => ({
					care_class: c.care_class,
					code: codes[c.care_class] || undefined
				}))
			}
		});
		busy = false;
		if (data) {
			failure = null;
			saved = true;
			take(data);
			await load();
		} else failure = errorText(error);
	}

	async function sendAll() {
		busy = true;
		const { data, error } = await api.POST('/api/v1/facilities/{facility_id}/bpjs/aplicares/send', {
			params: { path: { facility_id } }
		});
		busy = false;
		if (data) rooms = data.items;
		else failure = errorText(error);
	}
</script>

{#if current?.available}
	<Card
		title="Ketersediaan tempat tidur (Aplicares)"
		description="Setiap kali tempat tidur di sebuah kamar berubah, jumlah kapasitas dan yang kosong dikirim ke BPJS."
	>
		<FormError message={failure} />
		<form class="grid gap-3" onsubmit={save}>
			<label class="flex items-center gap-2 text-sm">
				<input type="checkbox" bind:checked={form.enabled} /> Kirim ketersediaan tempat tidur ke BPJS
			</label>
			<div class="grid gap-3 sm:grid-cols-2">
				<Field label="Alamat Aplicares" id="apl-url">
					<Input id="apl-url" bind:value={form.aplicares_url} placeholder="https://…" />
				</Field>
				<Field
					label={current.has_user_key
						? 'User key Aplicares (kosongkan jika tidak diganti)'
						: 'User key Aplicares (kosongkan untuk memakai user key VClaim)'}
					id="apl-key"
				>
					<Input id="apl-key" type="password" bind:value={form.user_key} autocomplete="off" />
				</Field>
			</div>
			<details class="text-sm">
				<summary class="cursor-pointer font-medium">Kode kelas BPJS</summary>
				<p class="my-2 text-muted-foreground">
					Cocokkan dengan referensi kelas Aplicares dari BPJS. Kosongkan untuk memakai kode bawaan.
				</p>
				<div class="grid gap-2 sm:grid-cols-3">
					{#each current.classes as c (c.care_class)}
						<Field label={t(`care_class.${c.care_class}`)} id={`apl-${c.care_class}`}>
							<Input
								id={`apl-${c.care_class}`}
								bind:value={codes[c.care_class]}
								placeholder={c.default_code}
							/>
						</Field>
					{/each}
				</div>
			</details>
			<div class="flex flex-wrap items-center gap-3">
				<Button type="submit" loading={busy}>{t('action.save')}</Button>
				{#if current.enabled}
					<Button variant="outline" loading={busy} onclick={sendAll}>
						Kirim ulang semua kamar
					</Button>
				{/if}
				{#if saved}<Badge tone="success">Tersimpan</Badge>{/if}
			</div>
		</form>
		{#if rooms.length > 0}
			<div class="mt-4 overflow-x-auto">
				<table class="w-full text-left text-sm">
					<thead class="border-b text-muted-foreground">
						<tr>
							<th class="px-2 py-2 font-medium">Kamar</th>
							<th class="px-2 py-2 font-medium">Kelas</th>
							<th class="px-2 py-2 font-medium">Kosong / kapasitas</th>
							<th class="px-2 py-2 font-medium">Di BPJS</th>
						</tr>
					</thead>
					<tbody class="divide-y">
						{#each rooms as r (r.room_id)}
							<tr>
								<td class="px-2 py-2">
									<span class="font-medium">{r.unit_name} · {r.name}</span>
									<span class="font-mono text-xs text-muted-foreground">{r.code}</span>
								</td>
								<td class="px-2 py-2">{r.class_code}</td>
								<td class="px-2 py-2 tabular-nums">{r.available} / {r.capacity}</td>
								<td class="px-2 py-2">
									<Badge tone={tone(r.status)}>
										{r.status ? statusText[r.status] : 'Belum dikirim'}
									</Badge>
									{#if r.sent_at}
										<span class="block text-xs text-muted-foreground">
											{r.sent_available ?? 0} / {r.sent_capacity ?? 0} · {formatDateTime(r.sent_at)}
										</span>
									{/if}
									{#if r.last_error}
										<span class="block text-xs text-destructive">{r.last_error}</span>
									{/if}
								</td>
							</tr>
						{/each}
					</tbody>
				</table>
			</div>
		{/if}
	</Card>
{/if}
