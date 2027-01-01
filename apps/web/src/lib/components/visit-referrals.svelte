<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The referrals of a visit on the examination page. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
	import { Button, Card } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormError from '#lib/components/form-error.svelte';
	import ReasonDialog from '#lib/components/reason-dialog.svelte';
	import ReferralDialog from '#lib/components/referral-dialog.svelte';
	import { formatDate } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';

	let { visitId, diagnosis }: { visitId: string; diagnosis?: string } = $props();
	const facility_id = session.facilityId!;
	let items = $state<Schemas['PatientReferral'][]>([]);
	let adding = $state<Schemas['ReferralDirection'] | null>(null);
	let voiding = $state<string | null>(null);
	let failure = $state<string | null>(null);

	async function load() {
		const { data, error } = await api.GET(
			'/api/v1/facilities/{facility_id}/visits/{visit_id}/referrals',
			{ params: { path: { facility_id, visit_id: visitId } } }
		);
		failure = error ? errorText(error) : null;
		if (data) items = data.items;
	}
	$effect(() => {
		void visitId;
		void load();
	});

	async function takeBack(reason: string) {
		const { error } = await api.POST(
			'/api/v1/facilities/{facility_id}/referrals/{referral_id}/void',
			{ params: { path: { facility_id, referral_id: voiding! } }, body: { reason } }
		);
		if (error) return errorText(error);
		await load();
		return null;
	}
</script>

<Card title="Rujukan" contentClass="grid gap-3">
	<FormError message={failure} />
	<ul class="grid gap-2 text-sm">
		{#each items as r (r.id)}
			<li class="grid gap-0.5 rounded-lg border p-3">
				<span class="flex items-start justify-between gap-2">
					<span class="font-medium">
						{r.direction === 'in' ? 'Dari' : 'Ke'}
						{r.other_facility}
					</span>
					<Button size="sm" variant="ghost" onclick={() => (voiding = r.id)}>Hapus</Button>
				</span>
				<span class="text-xs text-muted-foreground">
					{formatDate(r.referred_on)}{r.number ? ` · ${r.number}` : ''} · {t(
						`visit.referral.kind.${r.kind}`
					)}
				</span>
				<span>{r.diagnosis}</span>
				{#if r.reason}<span class="text-muted-foreground">{r.reason}</span>{/if}
			</li>
		{:else}
			<li class="text-muted-foreground">Belum ada rujukan.</li>
		{/each}
	</ul>
	<div class="flex flex-wrap gap-2">
		<Button size="sm" variant="outline" onclick={() => (adding = 'out')}>Rujuk keluar</Button>
		{#if !items.some((r) => r.direction === 'in')}
			<Button size="sm" variant="outline" onclick={() => (adding = 'in')}>Rujukan masuk</Button>
		{/if}
	</div>
</Card>

{#if adding}
	<ReferralDialog
		{visitId}
		direction={adding}
		{diagnosis}
		onclose={() => (adding = null)}
		onsaved={() => {
			adding = null;
			void load();
		}}
	/>
{/if}
{#if voiding}
	<ReasonDialog
		title="Hapus rujukan"
		description="Untuk rujukan yang salah dicatat. Alasannya tersimpan."
		label="Hapus rujukan"
		act={takeBack}
		onclose={() => (voiding = null)}
	/>
{/if}
