<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Registers a patient who arrives at the emergency department: a known one,
     or one without identity, who gets a medical record number at once. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
	import { Button, Dialog, Field, Input, Select, Textarea } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import PatientSearch from '#lib/components/patient-search.svelte';
	import { readNumber } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';

	let {
		unitId,
		doctors,
		onsaved
	}: {
		unitId: string;
		doctors: Schemas['Employee'][];
		onsaved: (visit: Schemas['EmergencyVisit']) => void;
	} = $props();

	const modes: Schemas['ArrivalMode'][] = ['walk_in', 'ambulance', 'referral', 'police', 'other'];

	const facility_id = session.facilityId!;
	let open = $state(false);
	let failure = $state<string | null>(null);
	let busy = $state(false);
	let known = $state(true);
	let q = $state('');
	let results = $state<Schemas['PatientSummary'][]>([]);
	let picked = $state<Schemas['PatientSummary'] | null>(null);
	const emptyArrival = {
		sex: 'unknown' as Schemas['Sex'],
		estimated_age: '',
		arrival_mode: 'walk_in' as Schemas['ArrivalMode'],
		referred_from: '',
		brought_by: '',
		case_kind: 'non_trauma' as Schemas['CaseKind'],
		chief_complaint: '',
		practitioner_id: '',
		payer: 'self_pay' as Schemas['Payer']
	};
	let arrival = $state({ ...emptyArrival });

	export function start() {
		known = true;
		q = '';
		results = [];
		picked = null;
		arrival = { ...emptyArrival };
		failure = null;
		open = true;
	}

	function close() {
		open = false;
		failure = null;
	}

	async function arrive(e: SubmitEvent) {
		e.preventDefault();
		const age = readNumber(arrival.estimated_age);
		if (!known && (age === undefined || !Number.isInteger(age))) {
			failure = 'Isi perkiraan umur dalam tahun, dengan angka bulat.';
			return;
		}
		busy = true;
		const { data, error } = await api.POST('/api/v1/facilities/{facility_id}/emergency/arrivals', {
			params: { path: { facility_id } },
			body: {
				unit_id: unitId,
				patient_id: known ? picked?.id : undefined,
				unidentified: known ? undefined : { sex: arrival.sex, estimated_age: age! },
				arrival_mode: arrival.arrival_mode,
				referred_from: arrival.referred_from || undefined,
				brought_by: arrival.brought_by || undefined,
				case_kind: arrival.case_kind,
				chief_complaint: arrival.chief_complaint,
				practitioner_id: arrival.practitioner_id || undefined,
				payer: arrival.payer
			}
		});
		busy = false;
		if (data) {
			close();
			onsaved(data);
		} else failure = errorText(error);
	}
</script>

<Dialog {open} title="Pasien datang" size="lg" error={failure} onclose={close}>
	<form class="grid gap-3" onsubmit={arrive}>
		<div class="flex flex-wrap gap-1.5" role="group" aria-label="Identitas pasien">
			<Button size="sm" variant={known ? 'default' : 'outline'} onclick={() => (known = true)}>
				Pasien terdaftar
			</Button>
			<Button size="sm" variant={known ? 'outline' : 'default'} onclick={() => (known = false)}>
				Tanpa identitas
			</Button>
		</div>
		{#if known}
			{#if picked}
				<p class="text-sm">
					<strong>{picked.full_name}</strong> · No. RM {picked.mrn}
					<Button size="sm" variant="link" onclick={() => (picked = null)}>Ganti</Button>
				</p>
			{:else}
				<PatientSearch
					bind:q
					bind:results
					onpick={(p) => (picked = p)}
					onerror={(message) => (failure = message)}
				/>
			{/if}
		{:else}
			<p class="text-sm text-muted-foreground">
				Pasien mendapat No. RM sekarang. Lengkapi identitasnya di halaman pasien setelah diketahui.
			</p>
			<div class="grid gap-3 sm:grid-cols-2">
				<Field label="Jenis kelamin" id="sex">
					<Select id="sex" bind:value={arrival.sex}>
						<option value="male">Laki-laki</option>
						<option value="female">Perempuan</option>
						<option value="unknown">Tidak diketahui</option>
					</Select>
				</Field>
				<Field label="Perkiraan umur (tahun)" id="age">
					<Input id="age" inputmode="numeric" bind:value={arrival.estimated_age} />
				</Field>
			</div>
		{/if}
		<div class="grid gap-3 sm:grid-cols-2">
			<Field label="Cara datang" id="mode">
				<Select id="mode" bind:value={arrival.arrival_mode}>
					{#each modes as m (m)}<option value={m}>{t(`emergency.mode.${m}`)}</option>{/each}
				</Select>
			</Field>
			<Field label="Kasus" id="case">
				<Select id="case" bind:value={arrival.case_kind}>
					<option value="non_trauma">{t('emergency.case.non_trauma')}</option>
					<option value="trauma">{t('emergency.case.trauma')}</option>
				</Select>
			</Field>
			{#if arrival.arrival_mode === 'referral'}
				<Field label="Faskes perujuk" id="from">
					<Input id="from" bind:value={arrival.referred_from} />
				</Field>
			{/if}
			<Field label="Diantar oleh (opsional)" id="brought">
				<Input id="brought" bind:value={arrival.brought_by} />
			</Field>
			<Field label="Penjamin" id="payer">
				<Select id="payer" bind:value={arrival.payer}>
					<option value="self_pay">{t('payer.self_pay')}</option>
					<option value="bpjs">{t('payer.bpjs')}</option>
				</Select>
			</Field>
			<Field label="Dokter jaga (opsional)" id="arrival-doctor">
				<Select id="arrival-doctor" bind:value={arrival.practitioner_id}>
					<option value="">Belum ditentukan</option>
					{#each doctors as d (d.id)}<option value={d.id}>{d.full_name}</option>{/each}
				</Select>
			</Field>
		</div>
		<Field label="Keluhan utama" id="complaint">
			<Textarea id="complaint" rows={2} bind:value={arrival.chief_complaint} />
		</Field>
		<FormActions label="Daftarkan" loading={busy} disabled={known && !picked} oncancel={close} />
	</form>
</Dialog>
