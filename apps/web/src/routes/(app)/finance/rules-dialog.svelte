<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The posting rules. The dialog edits a copy, so cancelling leaves the
     listed rules alone. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText } from '@rosela/i18n';
	import { Dialog, Select } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import { session } from '#lib/session.svelte.js';
	import { ruleLabel } from './rules.js';

	type Rule = Schemas['PostingRule'];
	let {
		accounts,
		onsaved
	}: {
		accounts: Schemas['Account'][];
		onsaved: (rules: Rule[]) => void;
	} = $props();

	const facility_id = session.facilityId!;
	let open = $state(false);
	let failure = $state<string | null>(null);
	let busy = $state(false);
	let draftRules = $state<Rule[]>([]);

	export function start(rules: Rule[]) {
		draftRules = rules.map((r) => ({ ...r }));
		failure = null;
		open = true;
	}

	function close() {
		open = false;
		failure = null;
	}

	async function saveRules(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const { data, error } = await api.PUT(
			'/api/v1/facilities/{facility_id}/finance/posting-rules',
			{ params: { path: { facility_id } }, body: { rules: draftRules } }
		);
		busy = false;
		if (data) {
			close();
			onsaved(data.items);
		} else failure = errorText(error);
	}
</script>

<Dialog
	{open}
	title="Aturan posting"
	description="Akun aset untuk tiap cara bayar, akun pendapatan untuk tiap jenis rincian."
	size="lg"
	error={failure}
	onclose={close}
>
	<form class="grid gap-4" onsubmit={saveRules} novalidate>
		<div class="grid gap-2 text-sm">
			{#each draftRules as r (r.key)}
				<label class="grid sm:grid-cols-[1fr_16rem] items-center gap-2">
					<span>{ruleLabel(r.key)}</span>
					<Select
						value={r.account_id ?? ''}
						onchange={(ev: Event) => {
							const v = (ev.target as HTMLSelectElement).value;
							r.account_id = v || null;
						}}
					>
						<option value="">Belum diisi</option>
						{#each accounts.filter((a) => a.is_active && a.kind === (r.key.startsWith('payment.') ? 'asset' : 'revenue')) as a (a.id)}
							<option value={a.id}>{a.code} {a.name}</option>
						{/each}
					</Select>
				</label>
			{/each}
		</div>
		<FormActions loading={busy} oncancel={close} />
	</form>
</Dialog>
