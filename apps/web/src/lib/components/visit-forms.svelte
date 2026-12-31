<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The clinical forms of a visit, and the list to pick a new one from. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatDateTime, t } from '@rosela/i18n';
	import { Badge, Button, Card, Checkbox, Dialog, Field, Input, Select } from '@rosela/ui';
	import { resolve } from '$app/paths';
	import { api } from '#lib/api.js';
	import { categories, levelTone, monthsBetween, suits } from '#lib/clinical-forms.js';
	import FormError from '#lib/components/form-error.svelte';
	import { session } from '#lib/session.svelte.js';

	let {
		visitId,
		editable,
		patient
	}: {
		visitId: string;
		editable: boolean;
		patient: { sex: string; birthDate: string; visitDate: string };
	} = $props();

	const facility_id = session.facilityId!;
	/** The front office fills consents and letters only. */
	const clinical = session.can('emr.form.record');
	const canFill = clinical || session.can('emr.consent.record');
	const isDoctor = session.can('emr.diagnosis.write');
	let entries = $state<Schemas['FormEntry'][]>([]);
	let forms = $state<Schemas['FormSummary'][]>([]);
	let picking = $state(false);
	let search = $state('');
	let category = $state('');
	let everyone = $state(false);
	let failure = $state<string | null>(null);

	$effect(() => {
		api
			.GET('/api/v1/facilities/{facility_id}/visits/{visit_id}/forms', {
				params: { path: { facility_id, visit_id: visitId } }
			})
			.then(({ data, error }) => {
				entries = data?.items ?? [];
				failure = data ? null : errorText(error);
			});
	});

	async function pick() {
		picking = true;
		if (forms.length === 0) {
			const { data, error } = await api.GET('/api/v1/clinical-forms');
			forms = data?.items ?? [];
			if (error) failure = errorText(error);
		}
	}

	const inForce = $derived(entries.filter((e) => !e.replaced_by && e.status !== 'voided'));
	/** Forms filled again and again: one line each, with the newest record. */
	const repeated = $derived.by(() => {
		const signed = inForce.filter((e) => e.series && e.status === 'signed');
		return [...new Set(signed.map((e) => e.form))].map((form) => {
			const mine = signed
				.filter((e) => e.form === form)
				.toSorted((a, b) => b.observed_at.localeCompare(a.observed_at));
			return { form, newest: mine[0]!, count: mine.length };
		});
	});
	const single = $derived(inForce.filter((e) => !e.series || e.status === 'draft'));
	const ageMonths = $derived(monthsBetween(patient.birthDate, patient.visitDate));
	const groups = $derived.by(() => {
		const wanted = search.trim().toLowerCase();
		const found = forms.filter(
			(f) =>
				f.scope === 'visit' &&
				(f.author !== 'doctor' || isDoctor) &&
				(clinical || f.category === 'consent' || f.category === 'letter') &&
				(!category || f.category === category) &&
				(everyone || suits(f.applies, { sex: patient.sex, ageMonths })) &&
				`${f.title} ${f.group}`.toLowerCase().includes(wanted)
		);
		return [...new Set(found.map((f) => f.group))].map((name) => ({
			name,
			items: found.filter((f) => f.group === name)
		}));
	});
</script>

<Card title="Skrining, pengkajian dan formulir">
	<FormError message={picking ? null : failure} />
	{#if canFill && editable}
		<Button class="mb-4" size="sm" variant="outline" onclick={pick}>Isi formulir</Button>
	{/if}
	<ul class="grid gap-2 text-sm">
		{#each repeated as r (r.form)}
			<li class="grid gap-1 rounded-lg border p-3">
				<p class="flex flex-wrap items-center justify-between gap-2">
					<a
						class="font-semibold text-primary underline"
						href={resolve('/(app)/forms/visit/[visitId]/[code]/series', { visitId, code: r.form })}
					>
						{r.newest.title}
					</a>
					{#if r.newest.level}
						<Badge tone={levelTone(r.newest.level)}>{r.newest.outcome}</Badge>
					{/if}
				</p>
				<p class="flex flex-wrap items-center justify-between gap-2 text-xs text-muted-foreground">
					<span>{r.count} catatan, terakhir {formatDateTime(r.newest.observed_at)}</span>
					{#if canFill && editable}
						<Button
							size="sm"
							variant="outline"
							href={resolve('/(app)/forms/visit/[visitId]/[code]', { visitId, code: r.form })}
						>
							Catat lagi
						</Button>
					{/if}
				</p>
			</li>
		{/each}
		{#each single as e (e.id)}
			<li class="grid gap-1 rounded-lg border p-3">
				<p class="flex flex-wrap items-center justify-between gap-2">
					<a
						class="font-semibold text-primary underline"
						href={resolve('/(app)/forms/[formId]', { formId: e.id })}
					>
						{e.title}
					</a>
					{#if e.status === 'draft'}<Badge>{t('form.status.draft')}</Badge>
					{:else if e.level}<Badge tone={levelTone(e.level)}>{e.outcome}</Badge>{/if}
				</p>
				<p class="text-xs text-muted-foreground">
					{e.author_name} · {formatDateTime(e.signed_at ?? e.created_at)}
				</p>
			</li>
		{/each}
		{#if inForce.length === 0}
			<li class="text-muted-foreground">Belum ada formulir pada kunjungan ini.</li>
		{/if}
	</ul>
</Card>

<Dialog bind:open={picking} title="Pilih formulir" size="lg" error={failure}>
	<div class="grid gap-4 sm:grid-cols-2">
		<Field label="Cari formulir" id="form-search">
			<Input id="form-search" type="search" bind:value={search} placeholder="TBC, gizi, lansia" />
		</Field>
		<Field label="Jenis" id="form-category">
			<Select id="form-category" bind:value={category}>
				<option value="">Semua jenis</option>
				{#each categories as c (c)}<option value={c}>{t(`form.category.${c}`)}</option>{/each}
			</Select>
		</Field>
	</div>
	<label class="flex items-center gap-2 text-sm">
		<Checkbox bind:checked={everyone} />
		Tampilkan juga formulir untuk umur atau jenis kelamin lain
	</label>
	{#each groups as g (g.name)}
		<div class="grid gap-1.5">
			<h3 class="text-xs font-semibold text-muted-foreground">{g.name}</h3>
			<div class="grid gap-1.5 sm:grid-cols-2">
				{#each g.items as f (f.code)}
					<Button
						variant="outline"
						class="h-auto justify-start py-2 text-left whitespace-normal"
						href={resolve('/(app)/forms/visit/[visitId]/[code]', { visitId, code: f.code })}
					>
						{f.title}
					</Button>
				{/each}
			</div>
		</div>
	{:else}
		<p class="text-sm text-muted-foreground">Tidak ada formulir yang cocok.</p>
	{/each}
</Dialog>
