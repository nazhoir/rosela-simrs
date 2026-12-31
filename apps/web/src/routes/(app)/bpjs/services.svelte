<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The BPJS gateways beside VClaim, the online queue and Aplicares. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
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
	import FormActions from '#lib/components/form-actions.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import { given } from '#lib/forms.js';
	import { session } from '#lib/session.svelte.js';
	import Codes from './codes.svelte';

	const facility_id = session.facilityId!;
	/** Gateways that something here uses already. */
	const used: Schemas['BpjsService'][] = [
		'icare',
		'pcare',
		'primary_queue',
		'pharmacy',
		'medical_record'
	];
	let services = $state<Schemas['BpjsServiceSettings'][]>([]);
	let editing = $state<Schemas['BpjsServiceSettings'] | null>(null);
	let failure = $state<string | null>(null);
	let busy = $state(false);
	let form = $state({
		enabled: true,
		base_url: '',
		cons_id: '',
		secret: '',
		user_key: '',
		username: '',
		password: '',
		ppk_code: ''
	});

	onMount(async () => {
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/bpjs/services', {
			params: { path: { facility_id } }
		});
		if (data) services = data.items;
		else failure = errorText(error);
	});

	function edit(s: Schemas['BpjsServiceSettings']) {
		failure = null;
		form = {
			enabled: s.configured ? s.enabled : true,
			base_url: s.base_url,
			cons_id: s.cons_id ?? '',
			secret: '',
			user_key: '',
			username: s.username ?? '',
			password: '',
			ppk_code: s.ppk_code ?? ''
		};
		editing = s;
	}

	async function save(e: SubmitEvent) {
		e.preventDefault();
		if (!editing) return;
		busy = true;
		const { data, error } = await api.PUT(
			'/api/v1/facilities/{facility_id}/bpjs/services/{service}',
			{
				params: { path: { facility_id, service: editing.service } },
				body: {
					enabled: form.enabled,
					base_url: form.base_url,
					cons_id: given(form.cons_id),
					secret: given(form.secret),
					user_key: given(form.user_key),
					username: given(form.username),
					password: given(form.password),
					ppk_code: given(form.ppk_code)
				}
			}
		);
		busy = false;
		if (!data) {
			failure = errorText(error);
			return;
		}
		services = data.items;
		failure = null;
		editing = null;
	}
	const kept = (has: boolean) => (has ? 'Tersimpan. Kosongkan bila tidak diganti.' : undefined);
</script>

<Card title="Layanan BPJS lain" contentClass="grid gap-3">
	<FormError message={editing ? null : failure} />
	<DataTable
		columns={['Layanan', 'Alamat', 'Status', '']}
		rows={services.filter((s) => used.includes(s.service))}
	>
		{#snippet row(s)}
			<Table.Cell class="px-3 py-2 font-medium">{t(`bpjs.service.${s.service}`)}</Table.Cell>
			<Table.Cell class="px-3 py-2">{s.base_url || '-'}</Table.Cell>
			<Table.Cell class="px-3 py-2">
				<Badge tone={s.enabled ? 'success' : 'neutral'}>{s.enabled ? 'Aktif' : 'Nonaktif'}</Badge>
			</Table.Cell>
			<Table.Cell class="px-3 py-2 text-right">
				<Button size="sm" variant="ghost" onclick={() => edit(s)}>Ubah</Button>
			</Table.Cell>
		{/snippet}
	</DataTable>
</Card>

{#if services.some((s) => s.service === 'pcare' && s.configured)}
	<Codes
		service="pcare"
		title="Padanan kode PCare"
		description="Untuk FKTP. Obat tanpa kode dikirim dengan namanya; tindakan tanpa kode tidak dikirim."
		lookups={{
			polyclinic: 'pcare_polyclinics',
			doctor: 'pcare_doctors',
			drug: 'pcare_drugs',
			procedure: 'pcare_procedures'
		}}
	/>
{/if}

{#if services.some((s) => s.service === 'pharmacy' && s.configured)}
	<Codes
		service="pharmacy"
		title="Padanan obat Apotek Online"
		description="Hanya obat yang punya kode yang bisa diklaim."
		lookups={{ drug: 'pharmacy_dpho' }}
	/>
{/if}

<Dialog
	open={!!editing}
	title={editing ? t(`bpjs.service.${editing.service}`) : ''}
	description="Cons ID dan secret VClaim dipakai bila yang di sini kosong."
	size="lg"
	error={failure}
	onclose={() => {
		editing = null;
		failure = null;
	}}
>
	{#if editing}
		<form class="grid gap-3" onsubmit={save}>
			<label class="flex items-center gap-2 text-sm">
				<Checkbox bind:checked={form.enabled} /> Aktif
			</label>
			<div class="grid gap-3 sm:grid-cols-2">
				<Field label="Alamat layanan" id="service-url">
					<Input id="service-url" bind:value={form.base_url} placeholder="https://" />
				</Field>
				<Field label="User key" id="service-key" hint={kept(editing.has_user_key)}>
					<Input id="service-key" type="password" autocomplete="off" bind:value={form.user_key} />
				</Field>
				<Field label="Cons ID (opsional)" id="service-cons">
					<Input id="service-cons" autocomplete="off" bind:value={form.cons_id} />
				</Field>
				<Field label="Secret (opsional)" id="service-secret" hint={kept(editing.has_secret)}>
					<Input id="service-secret" type="password" autocomplete="off" bind:value={form.secret} />
				</Field>
				{#if editing.service === 'pcare'}
					<Field label="Username PCare" id="service-user">
						<Input id="service-user" autocomplete="off" bind:value={form.username} />
					</Field>
					<Field label="Password PCare" id="service-password" hint={kept(editing.has_password)}>
						<Input
							id="service-password"
							type="password"
							autocomplete="new-password"
							bind:value={form.password}
						/>
					</Field>
				{/if}
				{#if editing.service !== 'icare'}
					<Field label="Kode faskes di layanan ini (opsional)" id="service-ppk">
						<Input id="service-ppk" autocomplete="off" bind:value={form.ppk_code} />
					</Field>
				{/if}
			</div>
			<FormActions loading={busy} oncancel={() => (editing = null)} />
		</form>
	{/if}
</Dialog>
