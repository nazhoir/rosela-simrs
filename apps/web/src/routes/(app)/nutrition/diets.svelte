<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The diets the kitchen makes. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
	import { Button, Card, Dialog, Field, Input, Select } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import ActiveBadge from '#lib/components/active-badge.svelte';
	import FormActions from '#lib/components/form-actions.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import { readNumber } from '#lib/format.js';
	import { given } from '#lib/forms.js';
	import { session } from '#lib/session.svelte.js';

	let {
		diets,
		onchanged
	}: {
		diets: Schemas['Diet'][];
		onchanged: () => Promise<void>;
	} = $props();

	const kinds: Schemas['DietKind'][] = ['regular', 'soft', 'liquid', 'therapeutic', 'nil_by_mouth'];

	const facility_id = session.facilityId!;
	let open = $state(false);
	let failure = $state<string | null>(null);

	function close() {
		open = false;
		failure = null;
	}

	const emptyDiet = {
		code: '',
		name: '',
		kind: 'regular' as Schemas['DietKind'],
		energy_kcal: '',
		description: ''
	};
	let diet = $state({ ...emptyDiet });
	let dietEdit = $state<string | null>(null);
	function startDiet(x?: Schemas['Diet']) {
		failure = null;
		dietEdit = x?.id ?? null;
		diet = x
			? {
					code: x.code,
					name: x.name,
					kind: x.kind,
					energy_kcal: x.energy_kcal == null ? '' : String(x.energy_kcal),
					description: x.description ?? ''
				}
			: { ...emptyDiet };
		open = true;
	}
	async function saveDiet(e: SubmitEvent) {
		e.preventDefault();
		const energy = readNumber(diet.energy_kcal);
		if (Number.isNaN(energy)) {
			failure = 'Isi energi dengan angka.';
			return;
		}
		const existing = diets.find((x) => x.id === dietEdit);
		const body = {
			code: diet.code,
			name: diet.name,
			kind: diet.kind,
			energy_kcal: energy,
			description: given(diet.description),
			is_active: existing?.is_active ?? true
		};
		const { error } = dietEdit
			? await api.PUT('/api/v1/facilities/{facility_id}/nutrition/diets/{diet_id}', {
					params: { path: { facility_id, diet_id: dietEdit } },
					body
				})
			: await api.POST('/api/v1/facilities/{facility_id}/nutrition/diets', {
					params: { path: { facility_id } },
					body
				});
		if (error) failure = errorText(error);
		else {
			close();
			await onchanged();
		}
	}
	async function toggleDiet(x: Schemas['Diet']) {
		const { error } = await api.PUT('/api/v1/facilities/{facility_id}/nutrition/diets/{diet_id}', {
			params: { path: { facility_id, diet_id: x.id } },
			body: {
				code: x.code,
				name: x.name,
				kind: x.kind,
				energy_kcal: x.energy_kcal ?? undefined,
				description: x.description ?? undefined,
				is_active: !x.is_active
			}
		});
		if (error) failure = errorText(error);
		else await onchanged();
	}
</script>

<FormError message={open ? null : failure} />

<div><Button onclick={() => startDiet()}>Tambah jenis diet</Button></div>
<Card>
	<ul class="grid gap-2">
		{#each diets as x (x.id)}
			<li class="flex flex-wrap items-center justify-between gap-2 text-sm">
				<span>
					<span class="font-mono text-xs">{x.code}</span> · {x.name} · {t(`diet.kind.${x.kind}`)}
					{x.energy_kcal ? `· ${x.energy_kcal} kkal` : ''}
				</span>
				<span class="flex items-center gap-2">
					<ActiveBadge active={x.is_active} />
					<Button size="sm" variant="ghost" onclick={() => startDiet(x)}>Ubah</Button>
					<Button size="sm" variant="ghost" onclick={() => toggleDiet(x)}>
						{x.is_active ? 'Nonaktifkan' : 'Aktifkan'}
					</Button>
				</span>
			</li>
		{:else}
			<li class="text-sm text-muted-foreground">Belum ada jenis diet.</li>
		{/each}
	</ul>
</Card>

<Dialog {open} title={dietEdit ? 'Ubah diet' : 'Tambah diet'} error={failure} onclose={close}>
	<form class="grid gap-4" onsubmit={saveDiet} novalidate>
		<div class="grid gap-4 sm:grid-cols-2">
			<Field label="Kode" id="d-code">
				<Input id="d-code" bind:value={diet.code} disabled={!!dietEdit} />
			</Field>
			<Field label="Nama" id="d-name"><Input id="d-name" bind:value={diet.name} /></Field>
			<Field label="Jenis" id="d-kind">
				<Select id="d-kind" bind:value={diet.kind}>
					{#each kinds as k (k)}<option value={k}>{t(`diet.kind.${k}`)}</option>{/each}
				</Select>
			</Field>
			<Field label="Energi (kkal, opsional)" id="d-kcal">
				<Input id="d-kcal" type="number" min="0" bind:value={diet.energy_kcal} />
			</Field>
			<div class="sm:col-span-2">
				<Field label="Keterangan" id="d-desc">
					<Input id="d-desc" bind:value={diet.description} />
				</Field>
			</div>
		</div>
		<FormActions label={dietEdit ? t('action.save') : t('action.add')} oncancel={close} />
	</form>
</Dialog>
