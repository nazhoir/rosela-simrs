<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Rooms at SIRS Online: the kind of bed each one is there and what was
     last reported. A room without a kind is not reported. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatDateTime, t } from '@rosela/i18n';
	import { Badge, Button, Card, DataTable, Select, Table } from '@rosela/ui';
	import { onMount } from 'svelte';
	import { api } from '#lib/api.js';
	import FormError from '#lib/components/form-error.svelte';
	import { session } from '#lib/session.svelte.js';

	const facility_id = session.facilityId!;
	let rooms = $state<Schemas['SirsRoom'][]>([]);
	let types = $state<Schemas['CodedName'][]>([]);
	let failure = $state<string | null>(null);
	let busy = $state(false);
	const tone = {
		pending: 'neutral',
		sent: 'success',
		failed: 'danger',
		deleted: 'neutral'
	} as const;

	/** The kind a room has stays in the list when the service is away. */
	const choices = (r: Schemas['SirsRoom']) =>
		r.bed_type && !types.some((x) => x.code === r.bed_type!.code) ? [r.bed_type, ...types] : types;

	async function load() {
		const [a, b] = await Promise.all([
			api.GET('/api/v1/facilities/{facility_id}/kemkes/sirs/rooms', {
				params: { path: { facility_id } }
			}),
			api.GET('/api/v1/facilities/{facility_id}/kemkes/sirs/bed-types', {
				params: { path: { facility_id } }
			})
		]);
		if (a.data) rooms = a.data.items;
		if (b.data) types = b.data.items;
		const error = a.error ?? b.error;
		failure = error ? errorText(error) : null;
	}
	onMount(load);

	async function match(r: Schemas['SirsRoom'], code: string) {
		const { data, error } = await api.PUT(
			'/api/v1/facilities/{facility_id}/kemkes/sirs/rooms/{room_id}',
			{
				params: { path: { facility_id, room_id: r.room_id } },
				body: { bed_type: choices(r).find((x) => x.code === code) ?? null }
			}
		);
		failure = error ? errorText(error) : null;
		if (data) rooms = data.items;
	}

	async function sendAll() {
		busy = true;
		const { data, error } = await api.POST('/api/v1/facilities/{facility_id}/kemkes/sirs/send', {
			params: { path: { facility_id } }
		});
		busy = false;
		failure = error ? errorText(error) : null;
		if (data) rooms = data.items;
	}
</script>

<Card
	title="Tempat tidur di SIRS Online"
	description="Pilih jenis tempat tidur tiap kamar. Kamar tanpa jenis tidak dilaporkan. Tempat tidur yang sedang dibersihkan dihitung terisi."
	contentClass="grid gap-3"
>
	{#snippet actions()}
		<Button size="sm" variant="outline" loading={busy} onclick={sendAll}>Kirim ulang semua</Button>
	{/snippet}
	<FormError message={failure} />
	<DataTable
		columns={['Kamar', 'Jenis di SIRS Online', 'Terisi', 'Terakhir dilaporkan']}
		rows={rooms}
		empty="Belum ada kamar."
	>
		{#snippet row(r)}
			<Table.Cell class="px-3 py-2">
				<span class="font-medium">{r.unit_name} · {r.name}</span>
				<span class="block text-xs text-muted-foreground">
					{r.code} · {t(`care_class.${r.care_class}`)}
				</span>
			</Table.Cell>
			<Table.Cell class="px-3 py-2">
				<Select
					aria-label="Jenis tempat tidur {r.name}"
					value={r.bed_type?.code ?? ''}
					onchange={(e) => match(r, e.currentTarget.value)}
				>
					<option value="">Tidak dilaporkan</option>
					{#each choices(r) as x (x.code)}
						<option value={x.code}>{x.name}</option>
					{/each}
				</Select>
			</Table.Cell>
			<Table.Cell class="px-3 py-2 tabular-nums">{r.occupied} / {r.beds}</Table.Cell>
			<Table.Cell class="px-3 py-2">
				{#if r.status}
					<Badge tone={tone[r.status]}>{t(`kemkes.room_status.${r.status}`)}</Badge>
				{/if}
				{#if r.status === 'sent' && r.sent_at}
					<span class="block text-xs text-muted-foreground">
						{r.sent_occupied} / {r.sent_beds} · {formatDateTime(r.sent_at)}
					</span>
				{/if}
				{#if r.last_error}
					<span class="block text-xs text-destructive">{r.last_error}</span>
				{/if}
			</Table.Cell>
		{/snippet}
	</DataTable>
</Card>
