<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Blood handed out, with a slip to go along, and taking it back. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatRupiah } from '@rosela/i18n';
	import { Badge, Button, Card, Checkbox, Dialog, Field, Input } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import { formatDate, formatTime, monthStart, today } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';
	import { groupText } from './blood.js';
	import IssueDialog from './issue-dialog.svelte';

	type Issue = Schemas['BloodIssue'];
	const facility_id = session.facilityId!;
	const manages = session.can('blood.bank.manage');
	let from = $state(monthStart());
	let to = $state(today());
	let rows = $state<Issue[]>([]);
	let issuing = $state(false);
	let voiding = $state<Issue | null>(null);
	let back = $state({ reason: '', discard: false });
	let failure = $state<string | null>(null);
	let busy = $state(false);

	async function load() {
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/blood/issues', {
			params: { path: { facility_id }, query: { from, to } }
		});
		rows = data?.items ?? [];
		failure = data ? null : errorText(error);
	}
	$effect(() => {
		void load();
	});

	async function takeBack(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const { error } = await api.POST(
			'/api/v1/facilities/{facility_id}/blood/issues/{issue_id}/void',
			{ params: { path: { facility_id, issue_id: voiding!.id } }, body: back }
		);
		busy = false;
		failure = error ? errorText(error) : null;
		if (failure) return;
		voiding = null;
		await load();
	}
</script>

{#if !voiding}<FormError message={failure} />{/if}
<div class="flex flex-wrap items-end gap-3">
	<Field label="Dari" id="from"><Input id="from" type="date" bind:value={from} /></Field>
	<Field label="Sampai" id="to"><Input id="to" type="date" bind:value={to} /></Field>
	{#if manages}
		<Button class="ml-auto" onclick={() => (issuing = true)}>Serahkan darah</Button>
	{/if}
</div>
{#each rows as r (r.id)}
	<Card title={`${r.number} · ${r.recipient}`}>
		<div class="grid gap-2 text-sm">
			<p class="flex flex-wrap items-center gap-2">
				{#if r.void_reason}<Badge tone="danger">Dibatalkan</Badge>{/if}
				<span>
					{[
						formatTime(r.issued_at),
						r.mrn ? `RM ${r.mrn}` : null,
						`golongan ${groupText(r)}`,
						r.destination
					]
						.filter(Boolean)
						.join(' · ')}
				</span>
			</p>
			<p>Crossmatch: {r.crossmatch}</p>
			{#if r.exception}<p>Beda golongan atas izin: {r.exception}</p>{/if}
			{#if r.void_reason}<p>Alasan batal: {r.void_reason}</p>{/if}
			<ul class="grid gap-1">
				{#each r.bags as b (b.id)}
					<li>
						{b.component}
						{groupText(b)}, kantong {b.number}, kedaluwarsa {formatDate(b.expires_on)}
					</li>
				{/each}
			</ul>
			<p class="text-muted-foreground">
				Diserahkan {r.issued_by_name}, diterima {r.received_by}. Total
				<strong class="text-foreground">{formatRupiah(r.total)}</strong>
			</p>
			{#if r.note}<p>{r.note}</p>{/if}
			{#if manages && !r.void_reason}
				<div>
					<Button
						size="sm"
						variant="ghost"
						onclick={() => {
							voiding = r;
							back = { reason: '', discard: false };
							failure = null;
						}}
					>
						Batalkan penyerahan
					</Button>
				</div>
			{/if}
		</div>
	</Card>
{:else}
	<Card><p class="text-sm text-muted-foreground">Belum ada penyerahan pada periode ini.</p></Card>
{/each}

{#if issuing}
	<IssueDialog onclose={() => (issuing = false)} saved={load} />
{/if}

{#if voiding}
	<Dialog
		open
		title="Batalkan penyerahan"
		description="Biayanya dihapus dari tagihan pasien selama belum dibayar."
		error={failure}
		onclose={() => (voiding = null)}
	>
		<form class="grid gap-4" onsubmit={takeBack}>
			<Field label="Alasan" id="reason">
				<Input id="reason" required maxlength={300} bind:value={back.reason} />
			</Field>
			<label class="flex items-center gap-2 text-sm">
				<Checkbox bind:checked={back.discard} /> Darah tidak layak kembali ke stok, musnahkan
			</label>
			<FormActions
				label="Batalkan penyerahan"
				loading={busy}
				disabled={!back.reason.trim()}
				oncancel={() => (voiding = null)}
			/>
		</form>
	</Dialog>
{/if}
