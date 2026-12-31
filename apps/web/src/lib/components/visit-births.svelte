<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The children born in a visit, on the examination page of the mother. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatDateTime, t } from '@rosela/i18n';
	import { Button, Card } from '@rosela/ui';
	import { resolve } from '$app/paths';
	import { api } from '#lib/api.js';
	import BirthDialog from '#lib/components/birth-dialog.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import ReasonDialog from '#lib/components/reason-dialog.svelte';
	import { session } from '#lib/session.svelte.js';

	let { visitId }: { visitId: string } = $props();
	const facility_id = session.facilityId!;
	const canManage = session.can('patient.birth.manage');
	let items = $state<Schemas['Birth'][]>([]);
	let adding = $state(false);
	let voiding = $state<string | null>(null);
	let failure = $state<string | null>(null);
	const next = $derived(Math.max(0, ...items.map((b) => b.birth_order)) + 1);

	async function load() {
		const { data, error } = await api.GET(
			'/api/v1/facilities/{facility_id}/visits/{visit_id}/births',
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
		const { error } = await api.POST('/api/v1/facilities/{facility_id}/births/{birth_id}/void', {
			params: { path: { facility_id, birth_id: voiding! } },
			body: { reason }
		});
		if (error) return errorText(error);
		await load();
		return null;
	}
</script>

{#if items.length > 0 || canManage}
	<Card title="Kelahiran" contentClass="grid gap-3">
		<FormError message={failure} />
		<ul class="grid gap-2 text-sm">
			{#each items as b (b.id)}
				<li class="grid gap-0.5 rounded-lg border p-3">
					<span class="flex items-start justify-between gap-2">
						{#if b.child_id}
							<a
								class="font-medium text-primary underline"
								href={resolve('/(app)/patients/[id]', { id: b.child_id })}
							>
								{b.child_name} · {b.child_mrn}
							</a>
						{:else}
							<span class="font-medium">{t(`birth.outcome.${b.outcome}`)}</span>
						{/if}
						{#if canManage}
							<Button size="sm" variant="ghost" onclick={() => (voiding = b.id)}>Hapus</Button>
						{/if}
					</span>
					<span class="text-xs text-muted-foreground">
						{formatDateTime(b.born_at)} · {t(`sex.${b.sex}`)} · {t(`birth.delivery.${b.delivery}`)}
						{b.weight_g ? ` · ${b.weight_g} g` : ''}{b.length_cm ? ` · ${b.length_cm} cm` : ''}
					</span>
				</li>
			{:else}
				<li class="text-muted-foreground">Belum ada kelahiran di kunjungan ini.</li>
			{/each}
		</ul>
		{#if canManage}
			<div>
				<Button size="sm" variant="outline" onclick={() => (adding = true)}>
					{items.length ? 'Catat bayi berikutnya' : 'Catat kelahiran'}
				</Button>
			</div>
		{/if}
	</Card>
{/if}

{#if adding}
	<BirthDialog
		{visitId}
		{next}
		onclose={() => (adding = false)}
		onsaved={() => {
			adding = false;
			void load();
		}}
	/>
{/if}
{#if voiding}
	<ReasonDialog
		title="Hapus catatan kelahiran"
		description="Data pasien bayinya tetap ada."
		label="Hapus catatan"
		act={takeBack}
		onclose={() => (voiding = null)}
	/>
{/if}
