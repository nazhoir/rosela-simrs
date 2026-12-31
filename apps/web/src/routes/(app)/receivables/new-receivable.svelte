<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- A service billed outside a visit, or money lent. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
	import { Dialog, Field, Input, Select, Textarea } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import { today } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';
	import { rupiahInput } from '../cashier/money.js';

	let { guarantors, onsaved }: { guarantors: Schemas['Guarantor'][]; onsaved: () => void } =
		$props();

	const blank = () => ({
		kind: 'service' as Schemas['ReceivableKind'],
		guarantor_id: '',
		person_name: '',
		category: '',
		description: '',
		amount: '',
		method: 'cash' as Schemas['MoneyMethod'],
		issued_on: today(),
		due_on: ''
	});
	let open = $state(false);
	let form = $state(blank());
	let failure = $state<string | null>(null);
	let busy = $state(false);

	export function start() {
		form = blank();
		failure = null;
		open = true;
	}

	async function save(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const { error } = await api.POST('/api/v1/facilities/{facility_id}/receivables', {
			params: { path: { facility_id: session.facilityId! } },
			body: {
				kind: form.kind,
				guarantor_id: form.guarantor_id || null,
				person_name: form.guarantor_id ? undefined : form.person_name,
				category: form.category || undefined,
				description: form.description,
				amount: rupiahInput(form.amount),
				method: form.kind === 'loan' ? form.method : null,
				issued_on: form.issued_on,
				due_on: form.due_on || null
			}
		});
		busy = false;
		failure = error ? errorText(error) : null;
		if (error) return;
		open = false;
		onsaved();
	}
</script>

<Dialog bind:open title="Catat piutang lain" error={failure}>
	<form class="grid gap-4" onsubmit={save}>
		<div class="grid gap-4 sm:grid-cols-2">
			<Field label="Jenis" id="new-kind">
				<Select id="new-kind" bind:value={form.kind}>
					<option value="service">{t('receivable.kind.service')}</option>
					<option value="loan">{t('receivable.kind.loan')}</option>
				</Select>
			</Field>
			<Field label="Yang berutang" id="new-guarantor">
				<Select id="new-guarantor" bind:value={form.guarantor_id}>
					<option value="">Perorangan (tulis namanya)</option>
					{#each guarantors.filter((g) => g.is_active) as g (g.id)}
						<option value={g.id}>{g.name}</option>
					{/each}
				</Select>
			</Field>
			{#if !form.guarantor_id}
				<Field label="Nama" id="new-person">
					<Input id="new-person" bind:value={form.person_name} required />
				</Field>
			{/if}
			<Field label="Nominal (Rp)" id="new-amount">
				<Input id="new-amount" bind:value={form.amount} inputmode="decimal" required />
			</Field>
			<Field label="Kategori (opsional)" id="new-category">
				<Input id="new-category" bind:value={form.category} placeholder="Medical check up" />
			</Field>
			{#if form.kind === 'loan'}
				<Field label="Uangnya diberikan lewat" id="new-method">
					<Select id="new-method" bind:value={form.method}>
						{#each ['cash', 'transfer'] as m (m)}
							<option value={m}>{t(`payment.method.${m}`)}</option>
						{/each}
					</Select>
				</Field>
			{/if}
			<Field label="Tanggal" id="new-issued">
				<Input id="new-issued" type="date" max={today()} bind:value={form.issued_on} required />
			</Field>
			<Field label="Jatuh tempo (opsional)" id="new-due">
				<Input id="new-due" type="date" bind:value={form.due_on} />
			</Field>
		</div>
		<Field label="Keterangan" id="new-description">
			<Textarea id="new-description" rows={2} bind:value={form.description} required />
		</Field>
		<FormActions loading={busy} oncancel={() => (open = false)} />
	</form>
</Dialog>
