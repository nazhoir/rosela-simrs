<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The connection with Mandiri Inhealth, and the codes it uses for
     polyclinics, doctors and tariffs, with prices agreed on. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatRupiah, t } from '@rosela/i18n';
	import {
		Badge,
		Button,
		Card,
		Checkbox,
		DataTable,
		Dialog,
		Field,
		Input,
		Table
	} from '@rosela/ui';
	import { onMount } from 'svelte';
	import { api } from '#lib/api.js';
	import Facts from '#lib/components/facts.svelte';
	import FormActions from '#lib/components/form-actions.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import InhealthSearch from '#lib/components/inhealth-search.svelte';
	import ViewSwitch from '#lib/components/view-switch.svelte';
	import { given } from '#lib/forms.js';
	import { session } from '#lib/session.svelte.js';
	import { rupiahInput } from '../cashier/money.js';

	type Kind = Schemas['InhealthKind'];
	const facility_id = session.facilityId!;
	const kinds: Kind[] = ['tariff', 'polyclinic', 'doctor'];
	let current = $state<Schemas['InhealthSettings'] | null>(null);
	let connecting = $state(false);
	let form = $state({ enabled: false, base_url: '', provider_code: '', token: '' });
	let kind = $state<Kind>('tariff');
	let q = $state('');
	let rows = $state<Schemas['InhealthCode'][]>([]);
	let editing = $state<Schemas['InhealthCode'] | null>(null);
	let code = $state({ code: '', name: '', price: '' });
	let failure = $state<string | null>(null);
	let busy = $state(false);

	onMount(async () => {
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/inhealth/settings', {
			params: { path: { facility_id } }
		});
		current = data ?? null;
		if (error) failure = errorText(error);
	});

	async function load(of: Kind, text: string) {
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/inhealth/codes', {
			params: { path: { facility_id }, query: { kind: of, q: given(text) } }
		});
		if (of !== kind) return;
		rows = data?.items ?? [];
		if (error) failure = errorText(error);
	}
	$effect(() => {
		void load(kind, '');
	});

	async function connect(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const { data, error } = await api.PUT('/api/v1/facilities/{facility_id}/inhealth/settings', {
			params: { path: { facility_id } },
			body: { ...form, token: given(form.token) }
		});
		busy = false;
		failure = error ? errorText(error) : null;
		if (!data) return;
		current = data;
		connecting = false;
	}

	async function save(e: SubmitEvent) {
		e.preventDefault();
		if (!editing) return;
		busy = true;
		const { error } = await api.PUT('/api/v1/facilities/{facility_id}/inhealth/codes/{local_id}', {
			params: { path: { facility_id, local_id: editing.id } },
			body: {
				kind,
				code: given(code.code),
				name: given(code.name),
				price: kind === 'tariff' ? rupiahInput(code.price) || null : null
			}
		});
		busy = false;
		failure = error ? errorText(error) : null;
		if (error) return;
		editing = null;
		await load(kind, q);
	}
</script>

<FormError message={connecting || editing ? null : failure} />

{#if current}
	<Card title="Sambungan">
		{#snippet actions()}
			<div class="flex items-center gap-2">
				<Badge tone={current?.enabled ? 'success' : 'neutral'}>
					{current?.enabled ? 'Aktif' : 'Nonaktif'}
				</Badge>
				<Button
					size="sm"
					variant="outline"
					onclick={() => {
						failure = null;
						form = {
							enabled: current!.enabled,
							base_url: current!.base_url,
							provider_code: current!.provider_code,
							token: ''
						};
						connecting = true;
					}}
				>
					Ubah sambungan
				</Button>
			</div>
		{/snippet}
		<Facts
			items={[
				['Alamat layanan', current.base_url],
				['Kode provider', current.provider_code],
				['Token', current.configured ? 'Tersimpan' : null]
			]}
		/>
	</Card>
{/if}

<Card
	title="Kode Inhealth"
	description="Yang belum punya kode tampil lebih dulu. Tarif tanpa harga yang disepakati ditagih dengan tarif fasilitas."
	contentClass="grid gap-3"
>
	<div class="flex flex-wrap items-end justify-between gap-3">
		<ViewSwitch
			bind:value={kind}
			views={kinds.map((k) => [k, t(`inhealth.kind.${k}`)] as const)}
			label="Yang dipadankan"
		/>
		<form
			class="flex items-end gap-2"
			onsubmit={(e) => {
				e.preventDefault();
				void load(kind, q);
			}}
		>
			<Field label="Cari nama atau kode" id="codes-q">
				<Input id="codes-q" type="search" bind:value={q} />
			</Field>
			<Button type="submit" variant="outline">Cari</Button>
		</form>
	</div>
	<DataTable columns={['Nama', 'Kode', 'Harga', '']} {rows}>
		{#snippet row(x)}
			<Table.Cell class="px-3 py-2">{x.name}</Table.Cell>
			<Table.Cell class="px-3 py-2 {x.code ? 'font-mono' : 'text-muted-foreground'}">
				{x.code ?? 'Belum ada'}
				{#if x.code_name}
					<span class="block font-sans text-xs text-muted-foreground">{x.code_name}</span>
				{/if}
			</Table.Cell>
			<Table.Cell class="px-3 py-2 tabular-nums">
				{#if x.price}
					{formatRupiah(x.price)}
				{:else if x.own_price}
					<span class="text-muted-foreground">{formatRupiah(x.own_price)}</span>
				{/if}
			</Table.Cell>
			<Table.Cell class="px-3 py-2 text-right">
				<Button
					size="sm"
					variant="ghost"
					onclick={() => {
						failure = null;
						code = {
							code: x.code ?? '',
							name: x.code_name ?? '',
							price: x.price ? String(Number(x.price)).replace('.', ',') : ''
						};
						editing = x;
					}}
				>
					Ubah
				</Button>
			</Table.Cell>
		{/snippet}
	</DataTable>
</Card>

<Dialog
	bind:open={connecting}
	title="Sambungan Inhealth"
	error={failure}
	onclose={() => (failure = null)}
>
	<form class="grid gap-3" onsubmit={connect}>
		<label class="flex items-center gap-2 text-sm">
			<Checkbox bind:checked={form.enabled} /> Aktif
		</label>
		<Field label="Alamat layanan" id="inh-url">
			<Input id="inh-url" bind:value={form.base_url} placeholder="https://" />
		</Field>
		<Field label="Kode provider" id="inh-provider-code">
			<Input id="inh-provider-code" bind:value={form.provider_code} />
		</Field>
		<Field
			label="Token"
			id="inh-token"
			hint={current?.configured ? 'Tersimpan. Kosongkan bila tidak diganti.' : undefined}
		>
			<Input id="inh-token" type="password" autocomplete="off" bind:value={form.token} />
		</Field>
		<FormActions loading={busy} oncancel={() => (connecting = false)} />
	</form>
</Dialog>

<Dialog
	open={!!editing}
	title="Kode {editing?.name ?? ''}"
	description="Kosongkan kodenya untuk menghapus."
	error={failure}
	onclose={() => {
		editing = null;
		failure = null;
	}}
>
	{#if editing}
		<form class="grid gap-3" onsubmit={save}>
			{#if kind === 'polyclinic'}
				<InhealthSearch
					id="code-search"
					label="Cari poli di Inhealth"
					list="polyclinic"
					onpick={(x) => (code = { ...code, code: x.code, name: x.name })}
				/>
			{/if}
			<div class="grid gap-3 sm:grid-cols-2">
				<Field label="Kode" id="code-code">
					<Input id="code-code" bind:value={code.code} />
				</Field>
				<Field label="Nama di Inhealth (opsional)" id="code-name">
					<Input id="code-name" bind:value={code.name} />
				</Field>
				{#if kind === 'tariff'}
					<Field label="Harga yang disepakati (opsional)" id="code-price">
						<Input id="code-price" inputmode="numeric" bind:value={code.price} />
					</Field>
				{/if}
			</div>
			<FormActions loading={busy} oncancel={() => (editing = null)} />
		</form>
	{/if}
</Dialog>
