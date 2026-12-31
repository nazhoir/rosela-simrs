<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- What BPJS issues for a visit besides the SEP and the control letter: the
     order letter for admission, referrals and the back-referral programme;
     and the care history of the participant. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
	import { Button, Dialog, Field, Input, Select, Textarea } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import BpjsSearch from '#lib/components/bpjs-search.svelte';
	import FormActions from '#lib/components/form-actions.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import ReasonDialog from '#lib/components/reason-dialog.svelte';
	import { formatDate, readNumber, today } from '#lib/format.js';
	import { given } from '#lib/forms.js';
	import { session } from '#lib/session.svelte.js';

	let {
		visitId,
		data,
		inpatient,
		units,
		doctors,
		onchanged
	}: {
		visitId: string;
		data: Schemas['VisitBpjs'];
		inpatient: boolean;
		units: Schemas['Unit'][];
		doctors: Schemas['Employee'][];
		onchanged: () => void;
	} = $props();

	type Kind = Schemas['LetterKind'];
	const facility_id = session.facilityId!;
	const canIssue = session.can('bpjs.control.create');
	const canRead = session.can('emr.record.read');
	const extents: Schemas['ReferralExtent'][] = ['full', 'partial', 'return'];

	let dialog = $state<Kind | null>(null);
	let removing = $state<Schemas['BpjsLetter'] | null>(null);
	let failure = $state<string | null>(null);
	let busy = $state(false);
	let link = $state<string | null>(null);

	let order = $state({ card_number: '', planned_date: today(), unit_id: '', practitioner_id: '' });
	const emptyReferral = {
		to: null as { code: string; name: string } | null,
		level: '2',
		extent: 'full' as Schemas['ReferralExtent'],
		planned_date: today(),
		diagnosis_code: '',
		poli_code: '',
		note: ''
	};
	let referral = $state({ ...emptyReferral });
	let special = $state({ diagnoses: '', procedures: '' });
	let programme = $state<{ code: string; name: string } | null>(null);
	let drugs = $state<
		{ code: string; name: string; times: string; each: string; quantity: string }[]
	>([]);
	let advice = $state('');

	/** Codes typed in one box, separated by commas or spaces. */
	const codes = (text: string) => text.split(/[\s,;]+/).filter(Boolean);

	function open(kind: Kind) {
		failure = null;
		referral = { ...emptyReferral, diagnosis_code: data.sep?.diagnosis_code ?? '' };
		special = { diagnoses: data.sep?.diagnosis_code ?? '', procedures: '' };
		programme = null;
		drugs = [];
		advice = '';
		dialog = kind;
	}

	function close() {
		dialog = null;
		failure = null;
	}

	async function issue(e: SubmitEvent) {
		e.preventDefault();
		const path = { params: { path: { facility_id, visit_id: visitId } } };
		busy = true;
		let error: unknown;
		if (dialog === 'admission_order') {
			({ error } = await api.POST(
				'/api/v1/facilities/{facility_id}/visits/{visit_id}/bpjs/admission-orders',
				{ ...path, body: { ...order, card_number: given(order.card_number) } }
			));
		} else if (dialog === 'referral' && referral.to) {
			({ error } = await api.POST(
				'/api/v1/facilities/{facility_id}/visits/{visit_id}/bpjs/referrals',
				{
					...path,
					body: {
						to_code: referral.to.code,
						to_name: referral.to.name,
						extent: referral.extent,
						planned_date: referral.planned_date,
						diagnosis_code: referral.diagnosis_code,
						poli_code: given(referral.poli_code),
						note: given(referral.note)
					}
				}
			));
		} else if (dialog === 'special_referral') {
			({ error } = await api.POST(
				'/api/v1/facilities/{facility_id}/visits/{visit_id}/bpjs/special-referrals',
				{
					...path,
					body: { diagnoses: codes(special.diagnoses), procedures: codes(special.procedures) }
				}
			));
		} else if (dialog === 'back_referral' && programme) {
			({ error } = await api.POST(
				'/api/v1/facilities/{facility_id}/visits/{visit_id}/bpjs/back-referrals',
				{
					...path,
					body: {
						programme_code: programme.code,
						programme_name: programme.name,
						drugs: drugs.map((d) => ({
							code: d.code,
							name: d.name,
							times: readNumber(d.times) ?? 0,
							each: readNumber(d.each) ?? 0,
							quantity: readNumber(d.quantity) ?? 0
						})),
						advice: given(advice)
					}
				}
			));
		}
		busy = false;
		if (error) {
			failure = errorText(error as Parameters<typeof errorText>[0]);
			return;
		}
		close();
		onchanged();
	}

	async function remove(reason: string) {
		const { error } = await api.POST(
			'/api/v1/facilities/{facility_id}/bpjs/letters/{letter_id}/delete',
			{ params: { path: { facility_id, letter_id: removing!.id } }, body: { reason } }
		);
		if (error) return errorText(error);
		onchanged();
		return null;
	}

	async function history() {
		busy = true;
		const { data: found, error } = await api.POST(
			'/api/v1/facilities/{facility_id}/visits/{visit_id}/bpjs/care-history',
			{ params: { path: { facility_id, visit_id: visitId } } }
		);
		busy = false;
		failure = error ? errorText(error) : null;
		link = found?.url ?? null;
	}

	function told(l: Schemas['BpjsLetter']) {
		const c = l.content;
		if (c.kind === 'referral') return `${c.to_name}, ${c.diagnosis_code}`;
		if (c.kind === 'admission_order') return `${c.doctor_name}, poli ${c.poli_code}`;
		if (c.kind === 'special_referral') return c.diagnoses.join(', ');
		return `${c.programme_name}, ${c.drugs.length} obat`;
	}
</script>

<FormError message={dialog ? null : failure} />
{#if data.letters.length}
	<ul class="grid gap-1 text-sm">
		{#each data.letters as l (l.id)}
			<li class="flex flex-wrap items-center gap-x-2">
				{t(`bpjs.letter.${l.kind}`)}
				<strong class="font-mono">{l.number}</strong>
				<span class="text-muted-foreground">
					{l.planned_date ? `${formatDate(l.planned_date)} · ` : ''}{told(l)}
				</span>
				{#if canIssue}
					<Button size="sm" variant="ghost" onclick={() => (removing = l)}>Hapus</Button>
				{/if}
			</li>
		{/each}
	</ul>
{/if}
<div class="flex flex-wrap gap-2">
	{#if canIssue}
		{#if !inpatient}
			<Button size="sm" variant="outline" onclick={() => open('admission_order')}>Buat SPRI</Button>
		{/if}
		{#if data.sep}
			<Button size="sm" variant="outline" onclick={() => open('referral')}>Rujuk keluar</Button>
			{#if data.sep.referral_number}
				<Button size="sm" variant="outline" onclick={() => open('special_referral')}>
					Rujukan khusus
				</Button>
			{/if}
			<Button size="sm" variant="outline" onclick={() => open('back_referral')}>
				Program rujuk balik
			</Button>
		{/if}
	{/if}
	{#if canRead && data.sep}
		{#if link}
			<Button size="sm" variant="outline" href={link} target="_blank" rel="noopener noreferrer">
				Buka riwayat i-Care
			</Button>
		{:else}
			<Button size="sm" variant="outline" loading={busy} onclick={history}>Riwayat i-Care</Button>
		{/if}
	{/if}
</div>

<Dialog
	open={dialog !== null}
	title={dialog ? t(`bpjs.letter.${dialog}`) : ''}
	size="lg"
	error={failure}
	onclose={close}
>
	<form class="grid gap-4" onsubmit={issue}>
		{#if dialog === 'admission_order'}
			<div class="grid gap-3 sm:grid-cols-2">
				{#if !data.sep}
					<Field label="No. kartu BPJS" id="spri-card">
						<Input id="spri-card" inputmode="numeric" bind:value={order.card_number} />
					</Field>
				{/if}
				<Field label="Rencana masuk" id="spri-date">
					<Input id="spri-date" type="date" min={today()} bind:value={order.planned_date} />
				</Field>
				<Field label="Poli atau spesialisasi" id="spri-unit">
					<Select id="spri-unit" bind:value={order.unit_id}>
						<option value="">Pilih poli</option>
						{#each units as u (u.id)}<option value={u.id}>{u.name}</option>{/each}
					</Select>
				</Field>
				<Field label="Dokter" id="spri-doctor">
					<Select id="spri-doctor" bind:value={order.practitioner_id}>
						<option value="">Pilih dokter</option>
						{#each doctors as d (d.id)}<option value={d.id}>{d.full_name}</option>{/each}
					</Select>
				</Field>
			</div>
		{:else if dialog === 'referral'}
			<div class="grid gap-3 sm:grid-cols-2">
				<Field label="Tingkat fasilitas" id="ref-level">
					<Select id="ref-level" bind:value={referral.level}>
						{#each ['2', '1'] as l (l)}
							<option value={l}>{t(`bpjs.lookup_choice.level.${l}`)}</option>
						{/each}
					</Select>
				</Field>
				<Field label="Jenis rujukan" id="ref-extent">
					<Select id="ref-extent" bind:value={referral.extent}>
						{#each extents as x (x)}
							<option value={x}>{t(`bpjs.referral_extent.${x}`)}</option>
						{/each}
					</Select>
				</Field>
			</div>
			<BpjsSearch
				id="ref-to"
				label="Dirujuk ke"
				lookup="facilities"
				query={{ level: referral.level }}
				onpick={(x) => (referral.to = x)}
			/>
			{#if referral.to}
				<p class="text-sm">
					Tujuan <strong>{referral.to.name}</strong> ({referral.to.code})
				</p>
			{/if}
			<div class="grid gap-3 sm:grid-cols-3">
				<Field label="Rencana kunjungan" id="ref-date">
					<Input id="ref-date" type="date" bind:value={referral.planned_date} />
				</Field>
				<Field label="Diagnosis (ICD-10)" id="ref-dx">
					<Input id="ref-dx" bind:value={referral.diagnosis_code} />
				</Field>
				<Field label="Kode poli tujuan (opsional)" id="ref-poli">
					<Input id="ref-poli" bind:value={referral.poli_code} />
				</Field>
			</div>
			<Field label="Catatan (opsional)" id="ref-note">
				<Textarea id="ref-note" rows={2} bind:value={referral.note} />
			</Field>
		{:else if dialog === 'special_referral'}
			<p class="text-sm text-muted-foreground">
				Untuk hemodialisa, talasemia, hemofilia dan layanan berulang lain. Memperpanjang rujukan
				{data.sep?.referral_number}.
			</p>
			<Field
				label="Diagnosis (ICD-10)"
				id="special-dx"
				hint="Pisahkan dengan koma. Yang pertama diagnosis primer."
			>
				<Input id="special-dx" bind:value={special.diagnoses} />
			</Field>
			<Field label="Prosedur (ICD-9-CM, opsional)" id="special-px" hint="Pisahkan dengan koma.">
				<Input id="special-px" bind:value={special.procedures} />
			</Field>
		{:else if dialog === 'back_referral'}
			{#if programme}
				<p class="flex flex-wrap items-center gap-2 text-sm">
					Program <strong>{programme.name}</strong>
					<Button size="sm" variant="ghost" onclick={() => (programme = null)}>Ganti</Button>
				</p>
			{:else}
				<BpjsSearch
					id="prb-programme"
					label="Diagnosis program"
					lookup="back_referral_diagnoses"
					whole
					onpick={(x) => (programme = x)}
				/>
			{/if}
			<BpjsSearch
				id="prb-drug"
				label="Tambah obat program"
				lookup="back_referral_drugs"
				onpick={(x) => {
					if (!drugs.some((d) => d.code === x.code))
						drugs.push({ ...x, times: '1', each: '1', quantity: '30' });
				}}
			/>
			{#each drugs as d, n (d.code)}
				<fieldset class="grid gap-3 rounded-lg border p-3 sm:grid-cols-4">
					<legend class="px-1 text-sm font-medium">{d.name}</legend>
					<Field label="Kali sehari" id="prb-times-{n}">
						<Input id="prb-times-{n}" inputmode="numeric" bind:value={d.times} />
					</Field>
					<Field label="Sekali minum" id="prb-each-{n}">
						<Input id="prb-each-{n}" inputmode="numeric" bind:value={d.each} />
					</Field>
					<Field label="Jumlah" id="prb-quantity-{n}">
						<Input id="prb-quantity-{n}" inputmode="numeric" bind:value={d.quantity} />
					</Field>
					<div class="self-end">
						<Button size="sm" variant="ghost" onclick={() => drugs.splice(n, 1)}>Hapus</Button>
					</div>
				</fieldset>
			{/each}
			<Field label="Saran untuk FKTP (opsional)" id="prb-advice">
				<Textarea id="prb-advice" rows={2} bind:value={advice} />
			</Field>
		{/if}
		<FormActions
			label="Buat di BPJS"
			loading={busy}
			disabled={(dialog === 'admission_order' && (!order.unit_id || !order.practitioner_id)) ||
				(dialog === 'referral' && (!referral.to || !referral.diagnosis_code)) ||
				(dialog === 'special_referral' && !special.diagnoses.trim()) ||
				(dialog === 'back_referral' && (!programme || !drugs.length))}
			oncancel={close}
		/>
	</form>
</Dialog>

{#if removing}
	<ReasonDialog
		title="Hapus di BPJS"
		description="{t(`bpjs.letter.${removing.kind}`)} {removing.number} dihapus di BPJS dan di sini."
		label="Hapus"
		act={remove}
		onclose={() => (removing = null)}
	/>
{/if}
