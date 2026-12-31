<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Services of the Ministry of Health beside SATUSEHAT: the connections of
     Sisrute and SIRS Online, and which kind of bed each room is there. -->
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
	import Rooms from './rooms.svelte';

	const facility_id = session.facilityId!;
	const about: Record<Schemas['KemkesService'], string> = {
		sisrute:
			'Kirim rujukan ke rumah sakit lain dan jawab rujukan yang masuk, dari halaman Rujukan.',
		sirs_online: 'Lapor tempat tidur yang terisi ke SIRS Online setiap kali ada yang berubah.'
	};
	const code: Record<Schemas['KemkesService'], string> = {
		sisrute: 'Cons ID',
		sirs_online: 'Kode rumah sakit'
	};
	let services = $state<Schemas['KemkesSettings'][]>([]);
	let editing = $state<Schemas['KemkesSettings'] | null>(null);
	let form = $state({ enabled: true, base_url: '', user_code: '', password: '' });
	let failure = $state<string | null>(null);
	let busy = $state(false);
	const reporting = $derived(services.some((s) => s.service === 'sirs_online' && s.enabled));

	onMount(async () => {
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/kemkes/services', {
			params: { path: { facility_id } }
		});
		if (data) services = data.items;
		else failure = errorText(error);
	});

	function edit(s: Schemas['KemkesSettings']) {
		failure = null;
		form = {
			enabled: s.configured ? s.enabled : true,
			base_url: s.base_url,
			user_code: s.user_code,
			password: ''
		};
		editing = s;
	}

	async function save(e: SubmitEvent) {
		e.preventDefault();
		if (!editing) return;
		busy = true;
		const { data, error } = await api.PUT(
			'/api/v1/facilities/{facility_id}/kemkes/services/{service}',
			{
				params: { path: { facility_id, service: editing.service } },
				body: { ...form, password: given(form.password) }
			}
		);
		busy = false;
		failure = error ? errorText(error) : null;
		if (!data) return;
		services = data.items;
		editing = null;
	}
</script>

<div>
	<h1 class="text-2xl font-extrabold">{t('nav.kemkes')}</h1>
	<p class="text-sm text-muted-foreground">
		Akunnya diberikan Kementerian Kesehatan kepada fasilitas.
	</p>
</div>

<Card title="Sambungan" contentClass="grid gap-3">
	<FormError message={editing ? null : failure} />
	<DataTable columns={['Layanan', 'Alamat', 'Status', '']} rows={services}>
		{#snippet row(s)}
			<Table.Cell class="px-3 py-2">
				<span class="font-medium">{t(`kemkes.service.${s.service}`)}</span>
				<span class="block text-xs whitespace-normal text-muted-foreground">
					{about[s.service]}
				</span>
			</Table.Cell>
			<Table.Cell class="px-3 py-2">{s.base_url || '-'}</Table.Cell>
			<Table.Cell class="px-3 py-2">
				<Badge tone={s.enabled ? 'success' : 'neutral'}>{s.enabled ? 'Aktif' : 'Nonaktif'}</Badge>
			</Table.Cell>
			<Table.Cell class="px-3 py-2 text-right">
				<Button
					size="sm"
					variant="ghost"
					aria-label="Ubah {t(`kemkes.service.${s.service}`)}"
					onclick={() => edit(s)}
				>
					Ubah
				</Button>
			</Table.Cell>
		{/snippet}
	</DataTable>
</Card>

{#if reporting}
	<Rooms />
{/if}

<Dialog
	open={!!editing}
	title={editing ? t(`kemkes.service.${editing.service}`) : ''}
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
			<Field label="Alamat layanan" id="kemkes-url">
				<Input id="kemkes-url" bind:value={form.base_url} placeholder="https://" />
			</Field>
			<Field label={code[editing.service]} id="kemkes-code">
				<Input id="kemkes-code" autocomplete="off" bind:value={form.user_code} />
			</Field>
			<Field
				label="Password"
				id="kemkes-password"
				hint={editing.has_password ? 'Tersimpan. Kosongkan bila tidak diganti.' : undefined}
			>
				<Input
					id="kemkes-password"
					type="password"
					autocomplete="new-password"
					bind:value={form.password}
				/>
			</Field>
			<FormActions loading={busy} oncancel={() => (editing = null)} />
		</form>
	{/if}
</Dialog>
