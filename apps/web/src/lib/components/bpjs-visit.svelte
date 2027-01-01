<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The BPJS side of a visit: checking the participant, issuing the SEP
     from a referral, a control letter, an emergency or an admission order
     letter (SPRI), deleting it, and control letters for the next visit. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatDateTime, t } from '@rosela/i18n';
	import { Badge, Button, Card, Dialog, Field, Input, Select, Textarea } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import BpjsLetters from '#lib/components/bpjs-letters.svelte';
	import FormActions from '#lib/components/form-actions.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import { formatDate } from '#lib/format.js';
	import { activeDoctors, activeUnits } from '#lib/reference.js';
	import PcareVisit from '#lib/components/pcare-visit.svelte';
	import { session } from '#lib/session.svelte.js';

	let {
		visitId,
		emergency = false,
		inpatient = false
	}: { visitId: string; emergency?: boolean; inpatient?: boolean } = $props();
	const bases = $derived(
		inpatient
			? ['admission', 'primary_referral', 'hospital_referral']
			: ['primary_referral', 'hospital_referral', 'control']
	);

	const facility_id = session.facilityId!;
	const can = {
		check: session.can('bpjs.participant.read'),
		sep: session.can('bpjs.sep.manage'),
		control: session.can('bpjs.control.create')
	};
	let data = $state<Schemas['VisitBpjs'] | null>(null);
	let participant = $state<Schemas['Participant'] | null>(null);
	let referrals = $state<Schemas['Referral'][]>([]);
	let units = $state<Schemas['Unit'][]>([]);
	let doctors = $state<Schemas['Employee'][]>([]);
	let failure = $state<string | null>(null);
	let busy = $state(false);
	let dialog = $state<'sep' | 'letter' | null>(null);
	function openDialog(which: 'sep' | 'letter') {
		failure = null;
		dialog = which;
	}
	let card = $state('');
	let basis = $state<Schemas['SepBasis']>('primary_referral');
	let referral = $state<Schemas['Referral'] | null>(null);
	let controlNumber = $state('');
	let diagnosis = $state('');
	let phone = $state('');
	let note = $state('');
	let deleteReason = $state('');
	let letter = $state({ planned_date: '', unit_id: '', practitioner_id: '' });

	async function load() {
		const res = await api.GET('/api/v1/facilities/{facility_id}/visits/{visit_id}/bpjs', {
			params: { path: { facility_id, visit_id: visitId } }
		});
		if (res.data) data = res.data;
		else failure = errorText(res.error);
	}

	$effect(() => {
		void visitId;
		basis = emergency ? 'emergency' : inpatient ? 'admission' : 'primary_referral';
		load();
	});

	$effect(() => {
		if (!can.control) return;
		(async () => {
			const [u, d] = await Promise.all([
				activeUnits(facility_id, 'outpatient'),
				activeDoctors(facility_id)
			]);
			units = u.units;
			doctors = d;
		})();
	});

	async function check() {
		failure = null;
		busy = true;
		const digits = card.replace(/\D/g, '');
		const query = digits.length === 16 ? { nik: digits } : { card: digits };
		const p = await api.GET('/api/v1/facilities/{facility_id}/bpjs/participant', {
			params: { path: { facility_id }, query }
		});
		busy = false;
		if (!p.data) {
			failure = errorText(p.error);
			return;
		}
		participant = p.data;
		card = p.data.card_number;
		phone = phone || p.data.phone || '';
		if (emergency) return;
		const r = await api.GET('/api/v1/facilities/{facility_id}/bpjs/referrals', {
			params: { path: { facility_id }, query: { card: p.data.card_number } }
		});
		if (r.data) referrals = r.data.items;
		else failure = errorText(r.error);
	}

	function pick(r: Schemas['Referral']) {
		referral = r;
		basis = r.basis;
		if (r.diagnosis_code && !diagnosis) diagnosis = r.diagnosis_code;
	}

	async function issue(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const usesReferral = basis === 'primary_referral' || basis === 'hospital_referral';
		const res = await api.POST('/api/v1/facilities/{facility_id}/visits/{visit_id}/sep', {
			params: { path: { facility_id, visit_id: visitId } },
			body: {
				card_number: card.replace(/\D/g, ''),
				basis,
				referral_number: usesReferral ? referral?.number : undefined,
				referral_date: usesReferral ? referral?.date : undefined,
				referral_ppk: usesReferral ? referral?.from_code : undefined,
				control_number: basis === 'control' || basis === 'admission' ? controlNumber : undefined,
				diagnosis_code: diagnosis,
				phone,
				note: note || undefined
			}
		});
		busy = false;
		if (res.data) {
			failure = null;
			dialog = null;
			await load();
		} else failure = errorText(res.error);
	}

	async function remove(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const res = await api.POST('/api/v1/facilities/{facility_id}/visits/{visit_id}/sep/delete', {
			params: { path: { facility_id, visit_id: visitId } },
			body: { reason: deleteReason }
		});
		busy = false;
		if (res.data) {
			failure = null;
			data = res.data;
			deleteReason = '';
		} else failure = errorText(res.error);
	}

	async function addLetter(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const res = await api.POST(
			'/api/v1/facilities/{facility_id}/visits/{visit_id}/control-letters',
			{ params: { path: { facility_id, visit_id: visitId } }, body: letter }
		);
		busy = false;
		if (res.data) {
			failure = null;
			dialog = null;
			letter = { planned_date: '', unit_id: '', practitioner_id: '' };
			await load();
		} else failure = errorText(res.error);
	}
</script>

<Card title="BPJS" class="print:hidden">
	<div class="grid gap-4">
		<FormError message={dialog ? null : failure} />
		{#if data?.sep}
			<div class="grid gap-1 text-sm">
				<p>
					<span class="text-muted-foreground">No. SEP</span>
					<strong class="font-mono">{data.sep.number}</strong>
				</p>
				<p>
					{data.sep.participant_name} · {data.sep.card_number} · {data.sep.class_entitled ?? '-'}
				</p>
				<p class="text-muted-foreground">
					{t(`bpjs.basis.${data.sep.basis}`)}
					{data.sep.referral_number ? `· rujukan ${data.sep.referral_number}` : ''}
					{data.sep.control_number
						? `· ${data.sep.basis === 'admission' ? 'SPRI' : 'surat kontrol'} ${data.sep.control_number}`
						: ''}
					{data.sep.poli_code ? `· poli ${data.sep.poli_code}` : ''} · diagnosis awal
					{data.sep.diagnosis_code}
				</p>
			</div>
			{#if can.sep}
				<form class="flex flex-wrap items-end gap-2" onsubmit={remove}>
					<Field label="Alasan menghapus SEP" id="sep-reason">
						<Input id="sep-reason" bind:value={deleteReason} />
					</Field>
					<Button type="submit" variant="outline" size="sm" loading={busy}>Hapus SEP</Button>
				</form>
			{/if}

			{#if data.control_letters.length > 0}
				<ul class="grid gap-1 text-sm">
					{#each data.control_letters as c (c.id)}
						<li>
							Surat kontrol <strong class="font-mono">{c.number}</strong> · {formatDate(
								c.planned_date
							)} · {c.unit_name} · {c.doctor_name}
						</li>
					{/each}
				</ul>
			{/if}
			{#if can.control}
				<div>
					<Button size="sm" variant="outline" onclick={() => openDialog('letter')}>
						Buat surat kontrol
					</Button>
				</div>
			{/if}
		{:else if data && can.sep}
			<p class="text-sm text-muted-foreground">Belum ada SEP untuk kunjungan ini.</p>
			<div><Button size="sm" onclick={() => openDialog('sep')}>Buat SEP</Button></div>
		{:else if data}
			<p class="text-sm text-muted-foreground">Belum ada SEP untuk kunjungan ini.</p>
		{/if}
		{#if data}
			<BpjsLetters {visitId} {data} {inpatient} {units} {doctors} onchanged={load} />
		{/if}
		{#if data?.sep}
			<p class="text-xs text-muted-foreground">Dibuat {formatDateTime(data.sep.created_at)}</p>
		{/if}
	</div>
	<PcareVisit {visitId} card={data?.sep?.card_number} />
</Card>

<Dialog
	open={dialog === 'sep' && !!data}
	title="Buat SEP"
	size="lg"
	error={failure}
	onclose={() => {
		dialog = null;
		failure = null;
	}}
>
	<div class="grid gap-4">
		<div class="flex flex-wrap items-end gap-2">
			<Field label="No. kartu BPJS atau NIK" id="bpjs-card">
				<Input id="bpjs-card" inputmode="numeric" bind:value={card} />
			</Field>
			{#if can.check}
				<Button variant="outline" size="sm" loading={busy} onclick={check}>Cek peserta</Button>
			{/if}
		</div>
		{#if participant}
			<p class="text-sm">
				<strong>{participant.name}</strong> · {participant.card_number} ·
				<Badge tone={participant.active ? 'success' : 'danger'}>{participant.status}</Badge>
				· {participant.class_name ?? '-'} · {participant.kind ?? ''}
				{participant.primary_care_name ? `· FKTP ${participant.primary_care_name}` : ''}
			</p>
		{/if}

		<form class="grid gap-3" onsubmit={issue}>
			{#if !emergency}
				<div class="flex flex-wrap gap-1.5" role="radiogroup" aria-label="Dasar SEP">
					{#each bases as b (b)}
						<Button
							size="sm"
							variant={basis === b ? 'default' : 'outline'}
							role="radio"
							aria-checked={basis === b}
							onclick={() => (basis = b as Schemas['SepBasis'])}
						>
							{t(`bpjs.basis.${b}`)}
						</Button>
					{/each}
				</div>
				{#if basis === 'admission'}
					<p class="text-sm text-muted-foreground">
						Rujukan diambil dari SEP kunjungan asal pasien (IGD atau poliklinik).
					</p>
					{#each data?.open_admission_orders ?? [] as o (o.id)}
						<Button
							variant={controlNumber === o.number ? 'secondary' : 'ghost'}
							class="h-auto justify-start text-left whitespace-normal"
							onclick={() => (controlNumber = o.number)}
						>
							<strong class="font-mono">{o.number}</strong>
							{o.planned_date ? formatDate(o.planned_date) : ''}
						</Button>
					{/each}
					<Field label="Nomor surat perintah rawat inap (SPRI)" id="spri-number">
						<Input id="spri-number" bind:value={controlNumber} />
					</Field>
				{:else if basis === 'control'}
					{#if data?.open_control_letters.length}
						<ul class="grid gap-1">
							{#each data.open_control_letters as c (c.id)}
								<li>
									<Button
										variant="ghost"
										type="button"
										class="h-auto justify-stretch text-left font-normal whitespace-normal w-full rounded-md px-3 py-2 text-left text-sm hover:bg-muted {controlNumber ===
										c.number
											? 'bg-secondary'
											: ''}"
										onclick={() => (controlNumber = c.number)}
									>
										<strong class="font-mono">{c.number}</strong> · {formatDate(c.planned_date)} ·
										{c.unit_name} · {c.doctor_name}
									</Button>
								</li>
							{/each}
						</ul>
					{/if}
					<Field label="Nomor surat kontrol" id="control-number">
						<Input id="control-number" bind:value={controlNumber} />
					</Field>
				{:else}
					<ul class="grid gap-1">
						{#each referrals.filter((r) => r.basis === basis) as r (r.number)}
							<li>
								<Button
									variant="ghost"
									type="button"
									disabled={r.expired}
									class="h-auto justify-stretch text-left font-normal whitespace-normal w-full rounded-md px-3 py-2 text-left text-sm hover:bg-muted disabled:opacity-50 {referral?.number ===
									r.number
										? 'bg-secondary'
										: ''}"
									onclick={() => pick(r)}
								>
									<strong class="font-mono">{r.number}</strong> · {formatDate(r.date)} · {r.from_name}
									{r.poli_name ? `· ${r.poli_name}` : ''}
									{r.diagnosis_code ? `· ${r.diagnosis_code}` : ''}
									{r.expired ? '· kedaluwarsa' : `· berlaku sampai ${formatDate(r.valid_until)}`}
								</Button>
							</li>
						{:else}
							<li class="text-sm text-muted-foreground">
								{participant ? 'Tidak ada rujukan.' : 'Cek peserta untuk melihat rujukannya.'}
							</li>
						{/each}
					</ul>
				{/if}
			{/if}
			<div class="grid gap-3 sm:grid-cols-2">
				<Field label="Diagnosis awal (ICD-10)" id="sep-diagnosis">
					<Input id="sep-diagnosis" bind:value={diagnosis} />
				</Field>
				<Field label="No. telepon pasien" id="sep-phone">
					<Input id="sep-phone" inputmode="tel" bind:value={phone} />
				</Field>
			</div>
			<Field label="Catatan (opsional)" id="sep-note">
				<Textarea id="sep-note" rows={2} bind:value={note} />
			</Field>
			<FormActions
				label="Buat SEP"
				loading={busy}
				disabled={!card || !diagnosis || !phone}
				oncancel={() => (dialog = null)}
			/>
		</form>
	</div>
</Dialog>

<Dialog
	open={dialog === 'letter'}
	title="Surat kontrol"
	description="Untuk kunjungan berikutnya."
	size="lg"
	error={failure}
	onclose={() => {
		dialog = null;
		failure = null;
	}}
>
	<form class="grid gap-4" onsubmit={addLetter}>
		<div class="grid gap-3 sm:grid-cols-3">
			<Field label="Tanggal kontrol" id="control-date">
				<Input id="control-date" type="date" bind:value={letter.planned_date} />
			</Field>
			<Field label="Poli" id="control-unit">
				<Select id="control-unit" bind:value={letter.unit_id}>
					<option value="">Pilih poli</option>
					{#each units as u (u.id)}<option value={u.id}>{u.name}</option>{/each}
				</Select>
			</Field>
			<Field label="Dokter" id="control-doctor">
				<Select id="control-doctor" bind:value={letter.practitioner_id}>
					<option value="">Pilih dokter</option>
					{#each doctors as d (d.id)}<option value={d.id}>{d.full_name}</option>{/each}
				</Select>
			</Field>
		</div>
		<FormActions
			label="Buat surat kontrol"
			loading={busy}
			disabled={!letter.planned_date || !letter.unit_id || !letter.practitioner_id}
			oncancel={() => (dialog = null)}
		/>
	</form>
</Dialog>
