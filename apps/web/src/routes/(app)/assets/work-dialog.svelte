<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Reports something broken, or asks for maintenance, calibration or
     sterilization. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
	import { Checkbox, Dialog, Field, Input, Select, Textarea } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import { given } from '#lib/forms.js';
	import { session } from '#lib/session.svelte.js';

	let {
		open = $bindable(),
		assets,
		asset_id = '',
		units,
		onsaved
	}: {
		open: boolean;
		assets: Schemas['Asset'][];
		/** The piece it is about, when that is known. */
		asset_id?: string;
		units: Schemas['Unit'][];
		onsaved: () => void;
	} = $props();

	const facility_id = session.facilityId!;
	const kinds = ['repair', 'maintenance', 'calibration', 'sterilization'] as const;
	const blank = { kind: 'repair', subject: '', unit_id: '', urgent: false, description: '' };
	let form = $state({ ...blank });
	let picked = $state('');
	let failure = $state<string | null>(null);
	let busy = $state(false);
	const pieces = $derived(
		assets.filter(
			(a) =>
				a.status !== 'retired' && (form.kind !== 'sterilization' || a.kind === 'instrument_set')
		)
	);
	$effect(() => {
		if (open) {
			form = { ...blank };
			picked = asset_id;
			failure = null;
		}
	});

	async function save(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const { error } = await api.POST('/api/v1/facilities/{facility_id}/asset-work', {
			params: { path: { facility_id } },
			body: {
				kind: form.kind as Schemas['AssetWorkKind'],
				asset_id: picked || undefined,
				subject: picked ? undefined : given(form.subject),
				unit_id: form.unit_id || undefined,
				urgent: form.urgent,
				description: form.description
			}
		});
		busy = false;
		failure = error ? errorText(error) : null;
		if (!error) {
			open = false;
			onsaved();
		}
	}
</script>

<Dialog bind:open title="Minta pekerjaan" error={failure} size="sm">
	<form class="grid gap-4" onsubmit={save}>
		<Field label="Pekerjaan" id="work-kind">
			<Select id="work-kind" bind:value={form.kind}>
				{#each kinds as k (k)}<option value={k}>{t(`asset.work_kind.${k}`)}</option>{/each}
			</Select>
		</Field>
		<Field label="Aset" id="work-asset">
			<Select id="work-asset" bind:value={picked}>
				<option value="">Tidak terdaftar (tulis di bawah)</option>
				{#each pieces as a (a.id)}<option value={a.id}>{a.name} ({a.number})</option>{/each}
			</Select>
		</Field>
		{#if !picked}
			<Field label="Yang perlu dikerjakan" id="work-subject">
				<Input
					id="work-subject"
					bind:value={form.subject}
					placeholder="Atap ruang tunggu"
					required
				/>
			</Field>
		{/if}
		{#if units.length}
			<Field label="Unit (opsional)" id="work-unit">
				<Select id="work-unit" bind:value={form.unit_id}>
					<option value="">Unit aset ini</option>
					{#each units as u (u.id)}<option value={u.id}>{u.name}</option>{/each}
				</Select>
			</Field>
		{/if}
		<Field label="Keterangan" id="work-description">
			<Textarea id="work-description" rows={3} bind:value={form.description} required />
		</Field>
		<label class="flex items-center gap-2 text-sm">
			<Checkbox bind:checked={form.urgent} />
			Segera
		</label>
		<FormActions label="Kirim" loading={busy} oncancel={() => (open = false)} />
	</form>
</Dialog>
