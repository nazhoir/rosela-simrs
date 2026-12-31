<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- How long, how much and what being late costs. -->
<script lang="ts">
	import { errorText } from '@rosela/i18n';
	import { Dialog, Field, Input } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import { session } from '#lib/session.svelte.js';
	import { rupiahInput } from '../cashier/money.js';

	let { onclose }: { onclose: () => void } = $props();
	const params = { path: { facility_id: session.facilityId! } };
	let days = $state('');
	let most = $state('');
	let fine = $state('');
	let failure = $state<string | null>(null);
	let busy = $state(false);

	$effect(() => {
		void api
			.GET('/api/v1/facilities/{facility_id}/library/settings', { params })
			.then(({ data, error }) => {
				failure = error ? errorText(error) : null;
				if (!data) return;
				days = String(data.loan_days);
				most = String(data.max_loans);
				fine = String(Number(data.daily_fine)).replace('.', ',');
			});
	});

	async function save(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const { error } = await api.PUT('/api/v1/facilities/{facility_id}/library/settings', {
			params,
			body: {
				loan_days: Number(days) || 0,
				max_loans: Number(most) || 0,
				daily_fine: rupiahInput(fine) || '0'
			}
		});
		busy = false;
		if (error) failure = errorText(error);
		else onclose();
	}
</script>

<Dialog
	open
	title="Aturan pinjam"
	description="Peminjaman yang sudah berjalan tetap memakai denda saat dipinjam."
	error={failure}
	{onclose}
>
	<form class="grid gap-4" onsubmit={save}>
		<Field label="Lama pinjam (hari)" id="rule-days">
			<Input id="rule-days" bind:value={days} inputmode="numeric" required />
		</Field>
		<Field label="Paling banyak dipinjam sekaligus" id="rule-most">
			<Input id="rule-most" bind:value={most} inputmode="numeric" required />
		</Field>
		<Field label="Denda telat per hari (Rp)" id="rule-fine">
			<Input id="rule-fine" bind:value={fine} inputmode="decimal" required />
		</Field>
		<FormActions label="Simpan aturan" loading={busy} oncancel={onclose} />
	</form>
</Dialog>
