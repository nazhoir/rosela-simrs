<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Writes the report of a pathology or microbiology study: as a draft, or
     released, or as a correction of a released one. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
	import { Button, Dialog, Field, Input, Select, Textarea } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import { given } from '#lib/forms.js';
	import { session } from '#lib/session.svelte.js';

	let { onsaved }: { onsaved: (study: Schemas['Study']) => void } = $props();

	interface Antibiotic {
		antibiotic: string;
		result: Schemas['Susceptibility'];
		mic: string;
		zone: string;
	}
	interface Isolate {
		organism: string;
		quantity: string;
		resistance: string;
		antibiotics: Antibiotic[];
	}

	const facility_id = session.facilityId!;
	const can = {
		write: session.can('lab.result.write'),
		release: session.can('lab.result.validate')
	};
	let study = $state<Schemas['Study'] | null>(null);
	let open = $state(false);
	let failure = $state<string | null>(null);
	let busy = $state(false);
	let pathology = $state({ macroscopic: '', microscopic: '', stains: '' });
	let microscopy = $state('');
	let growth = $state<Schemas['Growth']>('pending');
	let isolates = $state<Isolate[]>([]);
	let conclusion = $state('');
	let suggestion = $state('');
	let reason = $state('');
	let terms = $state<Schemas['MicrobiologyTerms']>({ organisms: [], antibiotics: [] });

	export function start(s: Schemas['Study']) {
		study = s;
		const from = s.draft ?? s.report;
		const f = from?.findings;
		pathology = {
			macroscopic: f?.kind === 'pathology' ? f.macroscopic : '',
			microscopic: f?.kind === 'pathology' ? f.microscopic : '',
			stains: (f?.kind === 'pathology' && f.stains) || ''
		};
		microscopy = (f?.kind === 'microbiology' && f.microscopy) || '';
		growth = f?.kind === 'microbiology' ? f.growth : 'pending';
		isolates = (f?.kind === 'microbiology' ? (f.isolates ?? []) : []).map((i) => ({
			organism: i.organism,
			quantity: i.quantity ?? '',
			resistance: i.resistance ?? '',
			antibiotics: (i.antibiotics ?? []).map((a) => ({
				antibiotic: a.antibiotic,
				result: a.result,
				mic: a.mic ?? '',
				zone: a.zone_mm?.toString() ?? ''
			}))
		}));
		conclusion = from?.conclusion ?? '';
		suggestion = from?.suggestion ?? '';
		reason = s.draft?.correction_reason ?? '';
		failure = null;
		open = true;
		if (s.kind === 'microbiology')
			api
				.GET('/api/v1/facilities/{facility_id}/lab/microbiology-terms', {
					params: { path: { facility_id } }
				})
				.then(({ data }) => {
					if (data) terms = data;
				});
	}

	const addIsolate = () =>
		isolates.push({ organism: '', quantity: '', resistance: '', antibiotics: [] });
	const addAntibiotic = (i: Isolate) =>
		i.antibiotics.push({ antibiotic: '', result: 'susceptible', mic: '', zone: '' });

	const findings = (): Schemas['StudyFindings'] =>
		study!.kind === 'pathology'
			? {
					kind: 'pathology',
					macroscopic: pathology.macroscopic,
					microscopic: pathology.microscopic,
					stains: given(pathology.stains)
				}
			: {
					kind: 'microbiology',
					microscopy: given(microscopy),
					growth,
					isolates: isolates.map((i) => ({
						organism: i.organism,
						quantity: given(i.quantity),
						resistance: given(i.resistance),
						antibiotics: i.antibiotics.map((a) => ({
							antibiotic: a.antibiotic,
							result: a.result,
							mic: given(a.mic),
							zone_mm: a.zone.trim() === '' ? undefined : Number(a.zone)
						}))
					}))
				};

	async function save(release: boolean) {
		busy = true;
		const { data, error } = await api.PUT(
			'/api/v1/facilities/{facility_id}/lab/studies/{study_id}/report',
			{
				params: { path: { facility_id, study_id: study!.id } },
				body: {
					findings: findings(),
					conclusion: given(conclusion),
					suggestion: given(suggestion),
					correction_reason: given(reason),
					release
				}
			}
		);
		busy = false;
		if (data) {
			open = false;
			onsaved(data);
		} else failure = errorText(error);
	}
</script>

<Dialog
	bind:open
	title="Hasil pemeriksaan"
	description={study ? `${study.patient_name} · ${study.number} · ${study.exam_name}` : undefined}
	size="xl"
	error={failure}
>
	{#if study?.kind === 'pathology'}
		<Field label="Makroskopik" id="macro">
			<Textarea id="macro" bind:value={pathology.macroscopic} rows={4} />
		</Field>
		<Field label="Mikroskopik" id="micro">
			<Textarea id="micro" bind:value={pathology.microscopic} rows={6} />
		</Field>
		<Field label="Pulasan khusus dan imunohistokimia (opsional)" id="stains">
			<Textarea id="stains" bind:value={pathology.stains} rows={2} />
		</Field>
	{:else if study}
		<datalist id="organisms">
			{#each terms.organisms as o (o)}<option value={o}></option>{/each}
		</datalist>
		<datalist id="antibiotics">
			{#each terms.antibiotics as a (a)}<option value={a}></option>{/each}
		</datalist>
		<div class="grid gap-4 sm:grid-cols-2">
			<Field label="Mikroskopik langsung (opsional)" id="microscopy">
				<Textarea
					id="microscopy"
					bind:value={microscopy}
					rows={2}
					placeholder="Pulasan Gram, BTA"
				/>
			</Field>
			<Field label="Biakan" id="growth">
				<Select id="growth" bind:value={growth}>
					{#each ['pending', 'no_growth', 'growth', 'contaminated'] as g (g)}
						<option value={g}>{t(`lab.growth.${g}`)}</option>
					{/each}
				</Select>
			</Field>
		</div>
		{#each isolates as i, n (n)}
			<div class="grid gap-3 rounded-lg border p-3">
				<div class="grid gap-3 sm:grid-cols-3">
					<Field label="Organisme" id="org-{n}">
						<Input id="org-{n}" bind:value={i.organism} list="organisms" />
					</Field>
					<Field label="Jumlah (opsional)" id="qty-{n}">
						<Input id="qty-{n}" bind:value={i.quantity} placeholder="> 10^5 CFU/mL" />
					</Field>
					<Field label="Resistansi (opsional)" id="res-{n}">
						<Input id="res-{n}" bind:value={i.resistance} placeholder="ESBL, MRSA" />
					</Field>
				</div>
				{#each i.antibiotics as a, m (m)}
					<div class="grid gap-2 sm:grid-cols-[2fr_1.5fr_1fr_1fr_auto]">
						<Input bind:value={a.antibiotic} list="antibiotics" aria-label="Antibiotik" />
						<Select bind:value={a.result} aria-label="Hasil {a.antibiotic}">
							{#each ['susceptible', 'intermediate', 'resistant'] as r (r)}
								<option value={r}>{t(`lab.susceptibility.${r}`)}</option>
							{/each}
						</Select>
						<Input bind:value={a.mic} placeholder="MIC" aria-label="MIC {a.antibiotic}" />
						<Input
							bind:value={a.zone}
							inputmode="numeric"
							placeholder="Zona mm"
							aria-label="Zona {a.antibiotic}"
						/>
						<Button variant="ghost" onclick={() => i.antibiotics.splice(m, 1)}>Hapus</Button>
					</div>
				{/each}
				<div class="flex flex-wrap gap-2">
					<Button size="sm" variant="outline" onclick={() => addAntibiotic(i)}>
						Tambah antibiotik
					</Button>
					<Button size="sm" variant="ghost" onclick={() => isolates.splice(n, 1)}>
						Hapus organisme
					</Button>
				</div>
			</div>
		{/each}
		<div>
			<Button size="sm" variant="outline" onclick={addIsolate}>Tambah organisme</Button>
		</div>
	{/if}
	<Field
		label={study?.kind === 'pathology' ? 'Kesimpulan' : 'Kesimpulan (opsional)'}
		id="study-conclusion"
	>
		<Textarea id="study-conclusion" bind:value={conclusion} rows={2} />
	</Field>
	<Field label="Saran (opsional)" id="study-suggestion">
		<Textarea id="study-suggestion" bind:value={suggestion} rows={2} />
	</Field>
	{#if study?.status === 'reported'}
		<Field label="Alasan koreksi" id="study-reason">
			<Input id="study-reason" bind:value={reason} />
		</Field>
	{/if}
	<div class="flex flex-wrap justify-end gap-2 border-t pt-4">
		<Button variant="outline" onclick={() => (open = false)}>{t('action.cancel')}</Button>
		{#if can.write}
			<Button variant="outline" loading={busy} onclick={() => save(false)}>Simpan draf</Button>
		{/if}
		{#if can.release}
			<Button loading={busy} onclick={() => save(true)}>Rilis hasil</Button>
		{/if}
	</div>
</Dialog>
