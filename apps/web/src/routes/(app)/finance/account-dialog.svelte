<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Adds an account to the chart. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
	import { Checkbox, Dialog, Field, Input, Select } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import { session } from '#lib/session.svelte.js';

	type Kind = Schemas['AccountKind'];
	let { onsaved }: { onsaved: () => void } = $props();

	const kinds: Kind[] = ['asset', 'liability', 'equity', 'revenue', 'expense'];

	const facility_id = session.facilityId!;
	let open = $state(false);
	let failure = $state<string | null>(null);
	let account = $state({ code: '', name: '', kind: 'expense' as Kind, is_cash: false });

	export function start() {
		failure = null;
		open = true;
	}

	function close() {
		open = false;
		failure = null;
	}

	async function saveAccount(e: SubmitEvent) {
		e.preventDefault();
		const { error } = await api.POST('/api/v1/facilities/{facility_id}/finance/accounts', {
			params: { path: { facility_id } },
			body: {
				...account,
				is_cash: account.is_cash && account.kind === 'asset',
				is_active: true
			}
		});
		if (error) failure = errorText(error);
		else {
			close();
			account = { code: '', name: '', kind: 'expense', is_cash: false };
			onsaved();
		}
	}
</script>

<Dialog {open} title="Tambah akun" error={failure} onclose={close}>
	<form class="grid gap-4" onsubmit={saveAccount} novalidate>
		<Field label="Kode" id="a-code">
			<Input id="a-code" bind:value={account.code} placeholder="5.1.05" />
		</Field>
		<Field label="Nama" id="a-name"><Input id="a-name" bind:value={account.name} /></Field>
		<Field label="Jenis" id="a-kind">
			<Select id="a-kind" bind:value={account.kind}>
				{#each kinds as k (k)}<option value={k}>{t(`account.kind.${k}`)}</option>{/each}
			</Select>
		</Field>
		{#if account.kind === 'asset'}
			<label class="flex items-center gap-2 text-sm">
				<Checkbox bind:checked={account.is_cash} />
				Akun kas atau rekening bank
			</label>
		{/if}
		<FormActions label={t('action.add')} oncancel={close} />
	</form>
</Dialog>
