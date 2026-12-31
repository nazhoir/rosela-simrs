<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The guarantee letter (SJP) of Mandiri Inhealth for a visit. Shows
     nothing while Inhealth is off or to whoever may not issue letters. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
	import { Button, Card, Dialog, Field, Input, Select, Textarea } from '@rosela/ui';
	import { resolve } from '$app/paths';
	import { api } from '#lib/api.js';
	import Facts from '#lib/components/facts.svelte';
	import FormActions from '#lib/components/form-actions.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import InhealthSearch from '#lib/components/inhealth-search.svelte';
	import ReasonDialog from '#lib/components/reason-dialog.svelte';
	import { formatDate, today } from '#lib/format.js';
	import { given } from '#lib/forms.js';
	import { session } from '#lib/session.svelte.js';

	let { visitId }: { visitId: string } = $props();
	const facility_id = session.facilityId!;
	const may = session.can('inhealth.letter.manage');
	const cares: Schemas['InhealthCare'][] = [
		'referred_outpatient',
		'referred_inpatient',
		'primary_outpatient',
		'primary_inpatient'
	];
	/** The classes used most; Inhealth has more, so another code can be typed. */
	const classes = [
		['000', 'Non kelas'],
		['100', 'Kelas 1'],
		['101', 'Kelas 2'],
		['102', 'Kelas 3'],
		['103', 'VIP'],
		['104', 'VVIP']
	];

	let data = $state<Schemas['VisitInhealth'] | null>(null);
	let member = $state<Schemas['InhealthMember'] | null>(null);
	let editing = $state(false);
	let removing = $state(false);
	let failure = $state<string | null>(null);
	let busy = $state(false);
	const empty = {
		card_number: '',
		care: 'referred_outpatient' as Schemas['InhealthCare'],
		polyclinic_code: '',
		referral_number: '',
		referral_provider: '',
		referred_on: '',
		diagnosis_code: '',
		second_diagnosis: '',
		class_code: '000',
		room_service_code: '',
		accident: 'none' as Schemas['InhealthAccident'],
		note: ''
	};
	let form = $state({ ...empty });
	const letter = $derived(data?.letter ?? null);

	async function load() {
		const { data: found, error } = await api.GET(
			'/api/v1/facilities/{facility_id}/visits/{visit_id}/inhealth',
			{ params: { path: { facility_id, visit_id: visitId } } }
		);
		failure = error ? errorText(error) : null;
		data = found ?? null;
	}
	$effect(() => {
		void visitId;
		if (may) void load();
	});

	function open() {
		if (!data) return;
		failure = null;
		member = null;
		form = letter
			? {
					card_number: letter.card_number,
					care: letter.care,
					polyclinic_code: letter.polyclinic_code,
					referral_number: letter.referral_number ?? '',
					referral_provider: letter.referral_provider ?? '',
					referred_on: letter.referred_on ?? '',
					diagnosis_code: letter.diagnosis_code,
					second_diagnosis: letter.second_diagnosis ?? '',
					class_code: letter.class_code,
					room_service_code: letter.room_service_code ?? '',
					accident: letter.accident,
					note: letter.note ?? ''
				}
			: {
					...empty,
					care: data.inpatient ? 'referred_inpatient' : 'referred_outpatient',
					polyclinic_code: data.polyclinic_code ?? '',
					diagnosis_code: data.diagnosis_code ?? ''
				};
		editing = true;
	}

	async function check() {
		busy = true;
		const { data: found, error } = await api.POST(
			'/api/v1/facilities/{facility_id}/inhealth/members',
			{
				params: { path: { facility_id } },
				body: {
					card_number: form.card_number,
					care: form.care,
					polyclinic_code: form.polyclinic_code
				}
			}
		);
		busy = false;
		failure = error ? errorText(error) : null;
		member = found ?? null;
		if (!found) return;
		form.referral_provider ||= found.provider_code ?? '';
		if (data?.inpatient && found.class_code) form.class_code = found.class_code;
	}

	async function save(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const body = {
			...form,
			referral_number: given(form.referral_number),
			referral_provider: given(form.referral_provider),
			referred_on: given(form.referred_on),
			second_diagnosis: given(form.second_diagnosis),
			room_service_code: given(form.room_service_code),
			note: given(form.note)
		};
		const { error } = letter
			? await api.PUT('/api/v1/facilities/{facility_id}/inhealth/letters/{letter_id}', {
					params: { path: { facility_id, letter_id: letter.id } },
					body
				})
			: await api.POST('/api/v1/facilities/{facility_id}/visits/{visit_id}/inhealth/letters', {
					params: { path: { facility_id, visit_id: visitId } },
					body
				});
		busy = false;
		if (error) {
			failure = errorText(error);
			return;
		}
		editing = false;
		await load();
	}

	async function remove(reason: string) {
		const { error } = await api.POST(
			'/api/v1/facilities/{facility_id}/inhealth/letters/{letter_id}/delete',
			{ params: { path: { facility_id, letter_id: letter!.id } }, body: { reason } }
		);
		if (error) return errorText(error);
		await load();
		return null;
	}
</script>

{#if data?.enabled}
	<Card title="Mandiri Inhealth" contentClass="grid justify-items-start gap-3">
		<FormError message={editing ? null : failure} />
		{#if letter}
			<Facts
				items={[
					['Nomor SJP', letter.number],
					['Peserta', `${letter.member_name} (${letter.card_number})`],
					['Pelayanan', t(`inhealth.care.${letter.care}`)],
					['Diagnosis', letter.diagnosis_code],
					['Produk', letter.plan],
					['Badan usaha', letter.company]
				]}
			/>
			<div class="flex flex-wrap gap-2">
				<Button
					size="sm"
					variant="outline"
					href={resolve('/(app)/inhealth/[letterId]', { letterId: letter.id })}
				>
					Rincian tagihan
				</Button>
				<Button size="sm" variant="outline" onclick={open}>Ubah SJP</Button>
				<Button size="sm" variant="ghost" onclick={() => (removing = true)}>Hapus SJP</Button>
			</div>
		{:else}
			<p class="text-sm text-muted-foreground">Bila pasien memakai kartu Inhealth, buat SJP-nya.</p>
			<Button size="sm" variant="outline" onclick={open}>Buat SJP</Button>
		{/if}
	</Card>
{/if}

<Dialog
	bind:open={editing}
	title={letter ? `Ubah SJP ${letter.number}` : 'Buat SJP Inhealth'}
	size="lg"
	error={failure}
	onclose={() => (failure = null)}
>
	<form class="grid gap-4" onsubmit={save}>
		<div class="grid gap-3 sm:grid-cols-2">
			<Field label="Pelayanan" id="inh-care">
				<Select id="inh-care" bind:value={form.care} disabled={!!letter}>
					{#each cares as c (c)}
						<option value={c}>{t(`inhealth.care.${c}`)}</option>
					{/each}
				</Select>
			</Field>
			<Field label="Kode poli" id="inh-poly">
				<Input id="inh-poly" bind:value={form.polyclinic_code} />
			</Field>
			<div class="flex items-end gap-2 sm:col-span-2">
				<Field label="Nomor kartu Inhealth" id="inh-card">
					<Input
						id="inh-card"
						autocomplete="off"
						bind:value={form.card_number}
						disabled={!!letter}
					/>
				</Field>
				{#if !letter}
					<Button
						variant="outline"
						loading={busy}
						disabled={!form.card_number.trim() || !form.polyclinic_code.trim()}
						onclick={check}
					>
						Periksa peserta
					</Button>
				{/if}
			</div>
		</div>
		{#if member}
			<div class="rounded-lg border bg-secondary/40 p-3" role="status">
				<Facts
					items={[
						['Nama', member.name],
						['Tanggal lahir', member.birth_date ? formatDate(member.birth_date) : null],
						['Produk', member.product],
						['Kelas', member.class_name],
						['Badan usaha', member.company],
						['Faskes tingkat pertama', member.provider_name]
					]}
				/>
			</div>
		{/if}
		<div class="grid gap-3 sm:grid-cols-3">
			<Field label="Nomor rujukan (opsional)" id="inh-ref">
				<Input id="inh-ref" bind:value={form.referral_number} />
			</Field>
			<Field label="Kode faskes perujuk (opsional)" id="inh-ref-from">
				<Input id="inh-ref-from" bind:value={form.referral_provider} />
			</Field>
			<Field label="Tanggal rujukan (opsional)" id="inh-ref-day">
				<Input id="inh-ref-day" type="date" max={today()} bind:value={form.referred_on} />
			</Field>
		</div>
		<InhealthSearch
			id="inh-provider"
			label="Cari faskes perujuk"
			list="provider"
			onpick={(x) => (form.referral_provider = x.code)}
		/>
		<div class="grid gap-3 sm:grid-cols-2">
			<Field label="Diagnosis utama (ICD-10)" id="inh-dx">
				<Input id="inh-dx" bind:value={form.diagnosis_code} />
			</Field>
			<Field label="Diagnosis tambahan (opsional)" id="inh-dx2">
				<Input id="inh-dx2" bind:value={form.second_diagnosis} />
			</Field>
			<Field label="Kode kelas rawat" id="inh-class" hint="000 untuk rawat jalan.">
				<Input
					id="inh-class"
					list="inh-classes"
					maxlength={3}
					bind:value={form.class_code}
					disabled={!!letter}
				/>
				<datalist id="inh-classes">
					{#each classes as [code, name] (code)}
						<option value={code}>{name}</option>
					{/each}
				</datalist>
			</Field>
			<Field label="Kode pelayanan ruang rawat (opsional)" id="inh-room">
				<Input id="inh-room" bind:value={form.room_service_code} disabled={!!letter} />
			</Field>
			<Field label="Kecelakaan" id="inh-accident">
				<Select id="inh-accident" bind:value={form.accident}>
					<option value="none">Bukan kecelakaan</option>
					<option value="work">Kecelakaan kerja</option>
					<option value="traffic">Kecelakaan lalu lintas</option>
				</Select>
			</Field>
			<Field label="Catatan (opsional)" id="inh-note">
				<Textarea id="inh-note" rows={2} bind:value={form.note} />
			</Field>
		</div>
		<FormActions
			label={letter ? 'Simpan' : 'Buat SJP'}
			loading={busy}
			oncancel={() => (editing = false)}
		/>
	</form>
</Dialog>

{#if removing && letter}
	<ReasonDialog
		title="Hapus SJP {letter.number}"
		description="SJP dihapus di Inhealth juga."
		label="Hapus SJP"
		act={remove}
		onclose={() => (removing = false)}
	/>
{/if}
