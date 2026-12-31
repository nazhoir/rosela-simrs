<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The visit at PCare, for primary care facilities: registered by the
     desk, then sent with what the record holds. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatDateTime, t } from '@rosela/i18n';
	import { Badge, Button, Checkbox, Dialog, Field, Input, Select, Textarea } from '@rosela/ui';
	import { onMount } from 'svelte';
	import { api } from '#lib/api.js';
	import { askTerms } from '#lib/bpjs.js';
	import type { Term } from '#lib/bpjs-terms.js';
	import BpjsSelect from '#lib/components/bpjs-select.svelte';
	import FormActions from '#lib/components/form-actions.svelte';
	import ReasonDialog from '#lib/components/reason-dialog.svelte';
	import { readNumber, today } from '#lib/format.js';
	import { given } from '#lib/forms.js';
	import { session } from '#lib/session.svelte.js';

	let { visitId, card = null }: { visitId: string; card?: string | null } = $props();

	// svelte-ignore state_referenced_locally
	const path = { facility_id: session.facilityId!, visit_id: visitId };
	const canSend = session.can('bpjs.pcare.manage');
	const cares: Schemas['PrimaryCare'][] = ['outpatient', 'inpatient', 'preventive'];
	const reasons: Schemas['ReferralReason'][] = [
		'none',
		'time',
		'age',
		'complication',
		'comorbidity'
	];

	let data = $state<Schemas['PcareVisit'] | null>(null);
	let dialog = $state<'register' | 'send' | null>(null);
	let cancelling = $state(false);
	let failure = $state<string | null>(null);
	let busy = $state(false);

	let desk = $state({
		card_number: '',
		care: 'outpatient' as Schemas['PrimaryCare'],
		sick: true,
		complaint: '',
		waist: ''
	});
	const emptyExam = {
		consciousness_code: '01',
		discharge_code: '',
		prognosis_code: '',
		food_allergy_code: '00',
		air_allergy_code: '00',
		drug_allergy_code: '00',
		other_therapy: '',
		supplies: '',
		internal_poli_code: ''
	};
	let exam = $state({ ...emptyExam });
	let referring = $state(false);
	const emptyReferral = {
		planned_date: today(),
		special: false,
		specialty: '',
		subspecialty_code: '',
		facility_type_code: '1',
		special_code: '',
		note: '',
		reason: 'none' as Schemas['ReferralReason'],
		reason_note: ''
	};
	let referral = $state({ ...emptyReferral });
	let provider = $state<Term | null>(null);
	let providers = $state<Term[] | null>(null);

	onMount(async () => {
		const { data: found } = await api.GET(
			'/api/v1/facilities/{facility_id}/visits/{visit_id}/bpjs/pcare',
			{ params: { path } }
		);
		data = found ?? null;
	});

	function open(what: 'register' | 'send') {
		failure = null;
		if (what === 'register') desk = { ...desk, card_number: desk.card_number || card || '' };
		else {
			const e = data?.examination;
			exam = {
				...emptyExam,
				prognosis_code: data?.suggested_prognosis ?? '',
				...(e && {
					consciousness_code: e.consciousness_code,
					discharge_code: e.discharge_code,
					prognosis_code: e.prognosis_code,
					food_allergy_code: e.food_allergy_code,
					air_allergy_code: e.air_allergy_code,
					drug_allergy_code: e.drug_allergy_code
				}),
				other_therapy: e?.other_therapy ?? '',
				supplies: e?.supplies ?? '',
				internal_poli_code: e?.internal_poli_code ?? ''
			};
			const r = e?.referral;
			referring = !!r;
			referral = {
				...emptyReferral,
				...(r && { planned_date: r.planned_date, reason: r.reason, special: !!r.special_code }),
				subspecialty_code: r?.subspecialty_code ?? '',
				facility_type_code: r?.facility_type_code ?? '1',
				special_code: r?.special_code ?? '',
				note: r?.note ?? '',
				reason_note: r?.reason_note ?? ''
			};
			provider = r ? { code: r.provider_code, name: r.provider_name } : null;
			providers = null;
		}
		dialog = what;
	}

	function took(result: { data?: Schemas['PcareVisit']; error?: unknown }) {
		busy = false;
		if (!result.data) {
			failure = errorText(result.error as Parameters<typeof errorText>[0]);
			return;
		}
		data = result.data;
		dialog = null;
		failure = null;
	}

	async function register(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		took(
			await api.POST('/api/v1/facilities/{facility_id}/visits/{visit_id}/bpjs/pcare/registration', {
				params: { path },
				body: {
					card_number: desk.card_number,
					care: desk.care,
					sick: desk.sick,
					complaint: given(desk.complaint),
					waist_cm: readNumber(desk.waist)
				}
			})
		);
	}

	async function findProviders() {
		busy = true;
		const { terms, error } = referral.special
			? await askTerms('pcare_special_facilities', {
					special: referral.special_code,
					card: data?.registration?.card_number,
					date: referral.planned_date
				})
			: await askTerms('pcare_referral_facilities', {
					subspecialty: referral.subspecialty_code,
					facility_type: referral.facility_type_code,
					date: referral.planned_date
				});
		busy = false;
		providers = terms;
		failure = error ? errorText(error) : null;
	}

	async function send(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		took(
			await api.POST('/api/v1/facilities/{facility_id}/visits/{visit_id}/bpjs/pcare/examination', {
				params: { path },
				body: {
					...exam,
					other_therapy: given(exam.other_therapy),
					supplies: given(exam.supplies),
					internal_poli_code: given(exam.internal_poli_code),
					referral:
						referring && provider
							? {
									planned_date: referral.planned_date,
									provider_code: provider.code,
									provider_name: provider.name,
									subspecialty_code: referral.special ? null : referral.subspecialty_code,
									facility_type_code: referral.special ? null : referral.facility_type_code,
									special_code: referral.special ? referral.special_code : null,
									note: given(referral.note),
									reason: referral.reason,
									reason_note: given(referral.reason_note)
								}
							: null
				}
			})
		);
	}

	async function cancel(reason: string) {
		const { data: left, error } = await api.POST(
			'/api/v1/facilities/{facility_id}/visits/{visit_id}/bpjs/pcare/cancel',
			{ params: { path }, body: { reason } }
		);
		if (!left) return errorText(error);
		data = left;
		return null;
	}
</script>

{#if data?.available}
	<section class="grid gap-2 border-t pt-3">
		<h3 class="font-semibold">PCare</h3>
		{#if data.registration}
			<p class="text-sm">
				Terdaftar dengan nomor urut
				<strong class="font-mono">{data.registration.queue_number}</strong>
				{#if data.visit_number}
					, kunjungan <strong class="font-mono">{data.visit_number}</strong>
				{/if}
			</p>
			{#if data.sent_at}
				<p class="text-xs text-muted-foreground">Dikirim {formatDateTime(data.sent_at)}</p>
			{/if}
			{#if data.items.length}
				<ul class="grid gap-1 text-sm">
					{#each data.items as i, n (n)}
						<li class="flex flex-wrap items-center gap-2">
							{i.name}
							<Badge tone={i.state === 'sent' ? 'success' : 'danger'}>
								{t(`bpjs.sent_state.${i.state}`)}
							</Badge>
							{#if i.message}<span class="text-muted-foreground">{i.message}</span>{/if}
						</li>
					{/each}
				</ul>
			{/if}
		{:else}
			<p class="text-sm text-muted-foreground">Kunjungan ini belum didaftarkan di PCare.</p>
		{/if}
		{#if canSend}
			<div class="flex flex-wrap gap-2">
				{#if data.registration}
					<Button size="sm" onclick={() => open('send')}>
						{data.visit_number ? 'Kirim ulang pemeriksaan' : 'Kirim pemeriksaan'}
					</Button>
					<Button size="sm" variant="outline" onclick={() => (cancelling = true)}>
						Batalkan di PCare
					</Button>
				{:else}
					<Button size="sm" onclick={() => open('register')}>Daftarkan di PCare</Button>
				{/if}
			</div>
		{/if}
	</section>
{/if}

<Dialog
	open={dialog === 'register'}
	title="Daftarkan di PCare"
	description="Tanda vital terakhir ikut dikirim."
	error={failure}
	onclose={() => (dialog = null)}
>
	<form class="grid gap-3" onsubmit={register}>
		<Field label="No. kartu BPJS" id="pcare-card">
			<Input id="pcare-card" inputmode="numeric" bind:value={desk.card_number} />
		</Field>
		<div class="grid gap-3 sm:grid-cols-2">
			<Field label="Perawatan" id="pcare-care">
				<Select id="pcare-care" bind:value={desk.care}>
					{#each cares as c (c)}<option value={c}>{t(`bpjs.primary_care.${c}`)}</option>{/each}
				</Select>
			</Field>
			<Field label="Lingkar perut (cm, opsional)" id="pcare-waist">
				<Input id="pcare-waist" inputmode="numeric" bind:value={desk.waist} />
			</Field>
		</div>
		<label class="flex items-center gap-2 text-sm">
			<Checkbox bind:checked={desk.sick} /> Kunjungan sakit
		</label>
		<Field label="Keluhan (opsional)" id="pcare-complaint">
			<Textarea id="pcare-complaint" rows={2} bind:value={desk.complaint} />
		</Field>
		<FormActions
			label="Daftarkan"
			loading={busy}
			disabled={!desk.card_number.trim()}
			oncancel={() => (dialog = null)}
		/>
	</form>
</Dialog>

<Dialog
	open={dialog === 'send'}
	title="Kirim pemeriksaan ke PCare"
	description="Keluhan, tanda vital, diagnosis, obat yang diserahkan dan tindakan diambil dari rekam medis."
	size="lg"
	error={failure}
	onclose={() => (dialog = null)}
>
	<form class="grid gap-4" onsubmit={send}>
		<div class="grid gap-3 sm:grid-cols-3">
			<BpjsSelect
				id="pcare-aware"
				label="Kesadaran"
				lookup="pcare_consciousness"
				bind:value={exam.consciousness_code}
			/>
			<BpjsSelect
				id="pcare-discharge"
				label="Status pulang"
				lookup="pcare_discharges"
				query={{ inpatient: String(data?.registration?.care === 'inpatient') }}
				bind:value={exam.discharge_code}
			/>
			<BpjsSelect
				id="pcare-prognosis"
				label="Prognosis"
				lookup="pcare_prognoses"
				bind:value={exam.prognosis_code}
			/>
			<BpjsSelect
				id="pcare-food"
				label="Alergi makanan"
				lookup="pcare_allergies"
				query={{ allergy: '01' }}
				bind:value={exam.food_allergy_code}
			/>
			<BpjsSelect
				id="pcare-air"
				label="Alergi udara"
				lookup="pcare_allergies"
				query={{ allergy: '02' }}
				bind:value={exam.air_allergy_code}
			/>
			<BpjsSelect
				id="pcare-drug"
				label="Alergi obat"
				lookup="pcare_allergies"
				query={{ allergy: '03' }}
				bind:value={exam.drug_allergy_code}
			/>
		</div>
		<div class="grid gap-3 sm:grid-cols-2">
			<Field
				label="Terapi non obat (opsional)"
				id="pcare-therapy"
				hint="Kosong berarti rencana dari catatan dokter."
			>
				<Textarea id="pcare-therapy" rows={2} bind:value={exam.other_therapy} />
			</Field>
			<Field label="BMHP (opsional)" id="pcare-supplies">
				<Textarea id="pcare-supplies" rows={2} bind:value={exam.supplies} />
			</Field>
		</div>
		<label class="flex items-center gap-2 text-sm">
			<Checkbox bind:checked={referring} /> Dirujuk ke rumah sakit
		</label>
		{#if referring}
			<fieldset class="grid gap-3 rounded-lg border p-3">
				<legend class="px-1 text-sm font-medium">Rujukan</legend>
				<div class="grid gap-3 sm:grid-cols-2">
					<Field label="Rencana berkunjung" id="pcare-date">
						<Input id="pcare-date" type="date" bind:value={referral.planned_date} />
					</Field>
					<label class="flex items-center gap-2 self-end pb-2 text-sm">
						<Checkbox bind:checked={referral.special} /> Rujukan khusus (HD, talasemia, hemofilia)
					</label>
					{#if referral.special}
						<BpjsSelect
							id="pcare-special"
							label="Jenis rujukan khusus"
							lookup="pcare_special_cases"
							bind:value={referral.special_code}
						/>
						<Field label="Catatan (opsional)" id="pcare-note">
							<Input id="pcare-note" bind:value={referral.note} />
						</Field>
					{:else}
						<BpjsSelect
							id="pcare-specialty"
							label="Spesialis"
							lookup="pcare_specialists"
							bind:value={referral.specialty}
						/>
						{#if referral.specialty}
							<BpjsSelect
								id="pcare-subspecialty"
								label="Subspesialis"
								lookup="pcare_subspecialists"
								query={{ specialty: referral.specialty }}
								bind:value={referral.subspecialty_code}
							/>
						{/if}
						<BpjsSelect
							id="pcare-type"
							label="Sarana"
							lookup="pcare_facility_types"
							bind:value={referral.facility_type_code}
						/>
					{/if}
				</div>
				<div class="flex flex-wrap items-center gap-2">
					<Button
						variant="outline"
						size="sm"
						loading={busy}
						disabled={referral.special ? !referral.special_code : !referral.subspecialty_code}
						onclick={findProviders}
					>
						Cari rumah sakit
					</Button>
					{#if provider}<span class="text-sm">Tujuan <strong>{provider.name}</strong></span>{/if}
				</div>
				{#if providers}
					<ul class="grid max-h-48 gap-1 overflow-y-auto">
						{#each providers as x (x.code)}
							<li>
								<Button
									variant={provider?.code === x.code ? 'secondary' : 'ghost'}
									class="h-auto w-full justify-start text-left whitespace-normal"
									onclick={() => (provider = x)}
								>
									{x.name}
								</Button>
							</li>
						{:else}
							<li class="text-sm text-muted-foreground">Tidak ada yang tersedia di hari itu.</li>
						{/each}
					</ul>
				{/if}
				<div class="grid gap-3 sm:grid-cols-2">
					<Field label="Alasan TACC" id="pcare-tacc">
						<Select id="pcare-tacc" bind:value={referral.reason}>
							{#each reasons as x (x)}
								<option value={x}>{t(`bpjs.referral_reason.${x}`)}</option>
							{/each}
						</Select>
					</Field>
					{#if referral.reason !== 'none'}
						<Field label="Keterangan TACC" id="pcare-tacc-note">
							<Input id="pcare-tacc-note" bind:value={referral.reason_note} />
						</Field>
					{/if}
				</div>
			</fieldset>
		{/if}
		<FormActions
			label="Kirim"
			loading={busy}
			disabled={!exam.discharge_code || !exam.prognosis_code || (referring && !provider)}
			oncancel={() => (dialog = null)}
		/>
	</form>
</Dialog>

{#if cancelling}
	<ReasonDialog
		title="Batalkan di PCare"
		description="Pemeriksaan, obat, tindakan dan pendaftarannya dihapus di PCare. Rekam medis di sini tetap."
		label="Batalkan"
		act={cancel}
		onclose={() => (cancelling = false)}
	/>
{/if}
