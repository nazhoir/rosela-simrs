<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Claims the medicines handed over at Apotek Online: which, how many and
     why BPJS pays for them. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
	import { Badge, Button, Checkbox, Dialog, Field, Input, Select } from '@rosela/ui';
	import { onMount } from 'svelte';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import ReasonDialog from '#lib/components/reason-dialog.svelte';
	import { readNumber } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';

	let { prescriptionId }: { prescriptionId: string } = $props();

	// svelte-ignore state_referenced_locally
	const path = { facility_id: session.facilityId!, prescription_id: prescriptionId };
	const kinds: Schemas['DrugClaimKind'][] = ['chronic', 'back_referral', 'chemotherapy'];

	let data = $state<Schemas['PrescriptionClaim'] | null>(null);
	let open = $state(false);
	let deleting = $state(false);
	let failure = $state<string | null>(null);
	let busy = $state(false);
	let kind = $state<Schemas['DrugClaimKind']>('chronic');
	let repeatable = $state(false);
	let quantities = $state<Record<string, string>>({});

	const claim = $derived(data?.claim ?? null);
	const waiting = $derived(
		(data?.medicines ?? []).filter(
			(m) => !claim?.items.some((i) => i.id === m.id && i.state === 'sent')
		)
	);
	const chosen = $derived(
		waiting
			.map((m) => ({ id: m.id, quantity: readNumber(quantities[m.id]) ?? 0 }))
			.filter((x) => x.quantity > 0)
	);

	onMount(async () => {
		const { data: found } = await api.GET(
			'/api/v1/facilities/{facility_id}/pharmacy/prescriptions/{prescription_id}/bpjs-claim',
			{ params: { path } }
		);
		data = found ?? null;
	});

	/** What is proposed for a kind: chronic medicine beyond the first week. */
	function propose() {
		quantities = Object.fromEntries(
			waiting.map((m) => {
				const before = claim?.items.find((i) => i.id === m.id)?.quantity;
				return [m.id, String(before ?? (kind === 'chronic' ? m.chronic_quantity : m.quantity))];
			})
		);
	}

	function start() {
		if (claim) {
			kind = claim.kind;
			repeatable = claim.repeatable;
		}
		failure = null;
		propose();
		open = true;
	}

	async function send(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const { data: now, error } = await api.POST(
			'/api/v1/facilities/{facility_id}/pharmacy/prescriptions/{prescription_id}/bpjs-claim',
			{ params: { path }, body: { kind, repeatable, items: chosen } }
		);
		busy = false;
		if (!now) {
			failure = errorText(error);
			return;
		}
		data = now;
		open = false;
	}

	async function remove(reason: string) {
		const { data: left, error } = await api.POST(
			'/api/v1/facilities/{facility_id}/pharmacy/prescriptions/{prescription_id}/bpjs-claim/delete',
			{ params: { path }, body: { reason } }
		);
		if (!left) return errorText(error);
		data = left;
		return null;
	}
</script>

{#if data?.available}
	<section class="grid gap-2 border-t pt-3">
		<h3 class="font-semibold">Apotek Online BPJS</h3>
		{#if claim}
			<p class="text-sm">
				Klaim <strong class="font-mono">{claim.claim_number}</strong>, {t(
					`bpjs.drug_claim_kind.${claim.kind}`
				)}{claim.repeatable ? ', boleh iterasi' : ''}
			</p>
			<ul class="grid gap-1 text-sm">
				{#each claim.items as i (i.id)}
					<li class="flex flex-wrap items-center gap-2">
						{i.name}, {i.quantity} untuk {i.days} hari
						<Badge tone={i.state === 'sent' ? 'success' : 'danger'}>
							{t(`bpjs.sent_state.${i.state}`)}
						</Badge>
						{#if i.message}<span class="text-muted-foreground">{i.message}</span>{/if}
					</li>
				{/each}
			</ul>
		{:else}
			<p class="text-sm text-muted-foreground">Obat resep ini belum diklaim di luar paket.</p>
		{/if}
		<div class="flex flex-wrap gap-2">
			{#if waiting.length}
				<Button size="sm" variant="outline" onclick={start}>
					{claim ? 'Kirim obat yang belum' : 'Klaim obat'}
				</Button>
			{/if}
			{#if claim}
				<Button size="sm" variant="ghost" onclick={() => (deleting = true)}>Hapus klaim</Button>
			{/if}
		</div>
	</section>
{/if}

<Dialog
	{open}
	title="Klaim obat di Apotek Online"
	size="lg"
	error={failure}
	onclose={() => (open = false)}
>
	<form class="grid gap-4" onsubmit={send}>
		{#if !claim}
			<Field
				label="Jenis obat"
				id="claim-kind"
				hint="Obat kronis: tujuh hari pertama masuk paket, sisanya diklaim."
			>
				<Select id="claim-kind" bind:value={kind} onchange={propose}>
					{#each kinds as k (k)}
						<option value={k}>{t(`bpjs.drug_claim_kind.${k}`)}</option>
					{/each}
				</Select>
			</Field>
			<label class="flex items-center gap-2 text-sm">
				<Checkbox bind:checked={repeatable} /> Boleh diambil lagi tanpa resep baru (iterasi)
			</label>
		{/if}
		{#each waiting as m (m.id)}
			<Field
				label="{m.name}, diserahkan {m.quantity}"
				id="claim-{m.id}"
				hint={m.code
					? `${Number(m.a_day)} sehari. Isi 0 bila tidak diklaim.`
					: 'Belum punya kode Apotek Online.'}
			>
				<Input id="claim-{m.id}" inputmode="numeric" bind:value={quantities[m.id]} />
			</Field>
		{/each}
		<FormActions
			label="Kirim klaim"
			loading={busy}
			disabled={!chosen.length}
			oncancel={() => (open = false)}
		/>
	</form>
</Dialog>

{#if deleting && claim}
	<ReasonDialog
		title="Hapus klaim obat"
		description="Klaim {claim.claim_number} dihapus di Apotek Online dan di sini. Penyerahan obatnya tetap."
		label="Hapus"
		act={remove}
		onclose={() => (deleting = false)}
	/>
{/if}
