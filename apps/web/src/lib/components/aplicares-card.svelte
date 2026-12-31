<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Bed availability for BPJS (Aplicares): the gateway, the BPJS class code
     of each care class, and what BPJS was last told of each room. Rooms are
     sent by the worker whenever one of their beds changes. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatDateTime, t } from '@rosela/i18n';
	import {
		Badge,
		Button,
		Card,
		Checkbox,
		Collapsible,
		Dialog,
		Field,
		Input,
		Table
	} from '@rosela/ui';
	import { onMount } from 'svelte';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import Facts from '#lib/components/facts.svelte';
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
	let editing = $state(false);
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
	}

	function start() {
		if (!current) return;
		failure = null;
		saved = false;
		form = {
			enabled: current.enabled,
			aplicares_url: current.aplicares_url ?? '',
			user_key: ''
		};
		codes = Object.fromEntries(current.classes.map((c) => [c.care_class, c.code]));
		editing = true;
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
			editing = false;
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
		{#snippet actions()}
			<div class="flex flex-wrap items-center gap-2">
				<Badge tone={current?.enabled ? 'success' : 'neutral'}>
					{current?.enabled ? 'Aktif' : 'Nonaktif'}
				</Badge>
				{#if current?.enabled}
					<Button size="sm" variant="outline" loading={busy} onclick={sendAll}>
						Kirim ulang semua kamar
					</Button>
				{/if}
				<Button size="sm" variant="outline" onclick={start}>Ubah pengaturan</Button>
			</div>
		{/snippet}
		<FormError message={editing ? null : failure} />
		<Facts
			items={[
				['Alamat Aplicares', current.aplicares_url],
				['User key', current.has_user_key ? 'Tersimpan' : 'Memakai user key VClaim'],
				[
					'Kode kelas',
					current.classes
						.map((c) => `${t(`care_class.${c.care_class}`)} ${c.code || c.default_code}`)
						.join(', ')
				]
			]}
		/>
		{#if saved}<p class="mt-3 text-sm text-success" role="status">Tersimpan.</p>{/if}
		{#if rooms.length > 0}
			<div class="mt-4 overflow-x-auto">
				<Table.Root class="w-full text-left text-sm">
					<Table.Header class="border-b text-muted-foreground">
						<Table.Row>
							<Table.Head class="px-2 py-2 font-medium">Kamar</Table.Head>
							<Table.Head class="px-2 py-2 font-medium">Kelas</Table.Head>
							<Table.Head class="px-2 py-2 font-medium">Kosong / kapasitas</Table.Head>
							<Table.Head class="px-2 py-2 font-medium">Di BPJS</Table.Head>
						</Table.Row>
					</Table.Header>
					<Table.Body class="divide-y">
						{#each rooms as r (r.room_id)}
							<Table.Row>
								<Table.Cell class="px-2 py-2">
									<span class="font-medium">{r.unit_name} · {r.name}</span>
									<span class="font-mono text-xs text-muted-foreground">{r.code}</span>
								</Table.Cell>
								<Table.Cell class="px-2 py-2">{r.class_code}</Table.Cell>
								<Table.Cell class="px-2 py-2 tabular-nums">{r.available} / {r.capacity}</Table.Cell>
								<Table.Cell class="px-2 py-2">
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
								</Table.Cell>
							</Table.Row>
						{/each}
					</Table.Body>
				</Table.Root>
			</div>
		{/if}
	</Card>

	<Dialog
		bind:open={editing}
		title="Ketersediaan tempat tidur (Aplicares)"
		error={failure}
		onclose={() => (failure = null)}
	>
		<form class="grid gap-3" onsubmit={save}>
			<label class="flex items-center gap-2 text-sm">
				<Checkbox bind:checked={form.enabled} /> Kirim ketersediaan tempat tidur ke BPJS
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
			<Collapsible.Root class="text-sm">
				<Collapsible.Trigger
					class="cursor-pointer text-left underline-offset-4 hover:underline font-medium"
				>
					Kode kelas BPJS
				</Collapsible.Trigger>
				<Collapsible.Content>
					<p class="my-2 text-muted-foreground">
						Cocokkan dengan referensi kelas Aplicares dari BPJS. Kosongkan untuk memakai kode
						bawaan.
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
				</Collapsible.Content>
			</Collapsible.Root>
			<FormActions loading={busy} oncancel={() => (editing = false)} />
		</form>
	</Dialog>
{/if}
