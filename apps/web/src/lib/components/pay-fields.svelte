<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- How the facility pays or is paid outside the cashier: the day, cash or
     transfer, and the cash account it goes through. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { t } from '@rosela/i18n';
	import { Field, Input, Select } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import { today } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';
	import type { Pay } from './pay-fields.js';

	let { pay = $bindable(), id }: { pay: Pay; id: string } = $props();

	let accounts = $state<Schemas['Account'][]>([]);
	$effect(() => {
		api
			.GET('/api/v1/facilities/{facility_id}/finance/accounts', {
				params: { path: { facility_id: session.facilityId! } }
			})
			.then(({ data }) => (accounts = data?.items.filter((a) => a.is_cash && a.is_active) ?? []));
	});
</script>

<Field label="Tanggal" id="{id}-day">
	<Input id="{id}-day" type="date" max={today()} bind:value={pay.day} required />
</Field>
<Field label="Cara bayar" id="{id}-method">
	<Select id="{id}-method" bind:value={pay.method}>
		{#each ['cash', 'transfer'] as m (m)}
			<option value={m}>{t(`payment.method.${m}`)}</option>
		{/each}
	</Select>
</Field>
<Field label="Lewat akun" id="{id}-account">
	<Select id="{id}-account" bind:value={pay.account_id}>
		<option value="">Sesuai aturan cara bayar</option>
		{#each accounts as a (a.id)}<option value={a.id}>{a.code} {a.name}</option>{/each}
	</Select>
</Field>
<Field
	label={pay.method === 'transfer' ? 'Referensi transfer' : 'Nomor bukti (opsional)'}
	id="{id}-reference"
>
	<Input
		id="{id}-reference"
		bind:value={pay.reference}
		autocomplete="off"
		required={pay.method === 'transfer'}
	/>
</Field>
