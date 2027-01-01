<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Hands out bags to a patient here, or to someone elsewhere by name. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatRupiah } from '@rosela/i18n';
	import { Badge, Button, Checkbox, Dialog, Field, Input, Select, Textarea } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import PatientSearch from '#lib/components/patient-search.svelte';
	import { given, toggle } from '#lib/forms.js';
	import { formatDate } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';
	import { groupText } from './blood.js';
	import GroupFields from './group-fields.svelte';

	let { onclose, saved }: { onclose: () => void; saved: () => void } = $props();

	const facility_id = session.facilityId!;
	let outside = $state(false);
	let patient = $state<Schemas['PatientSummary'] | null>(null);
	let visits = $state<Schemas['Visit'][]>([]);
	let q = $state('');
	let results = $state<Schemas['PatientSummary'][]>([]);
	let bags = $state<Schemas['BloodBag'][]>([]);
	let chosen = $state<string[]>([]);
	let form = $state({
		visit_id: '',
		recipient: '',
		destination: '',
		blood_group: '' as Schemas['BloodGroup'] | '',
		rhesus: 'positive' as Schemas['Rhesus'],
		crossmatch: '',
		received_by: '',
		exception: '',
		note: ''
	});
	let failure = $state<string | null>(null);
	let busy = $state(false);

	$effect(() => {
		api
			.GET('/api/v1/facilities/{facility_id}/blood/bags', {
				params: { path: { facility_id }, query: {} }
			})
			.then(({ data }) => (bags = data?.items.filter((b) => !b.expired) ?? []));
	});

	async function pick(p: Schemas['PatientSummary']) {
		patient = p;
		results = [];
		const { data } = await api.GET(
			'/api/v1/facilities/{facility_id}/patients/{patient_id}/visits',
			{ params: { path: { facility_id, patient_id: p.id } } }
		);
		visits = data?.items.filter((v) => v.status !== 'cancelled') ?? [];
		form.visit_id = visits[0]?.id ?? '';
	}

	const picked = $derived(bags.filter((b) => chosen.includes(b.id)));
	const total = $derived(picked.reduce((s, b) => s + Number(b.price), 0));
	const same = (b: Schemas['BloodBag']) => b.blood_group === form.blood_group;
	/** The recipient's own group first, then what expires first. */
	const sorted = $derived(
		[...bags].sort(
			(a, b) => Number(same(b)) - Number(same(a)) || a.expires_on.localeCompare(b.expires_on)
		)
	);

	async function save(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const { error } = await api.POST('/api/v1/facilities/{facility_id}/blood/issues', {
			params: { path: { facility_id } },
			body: {
				visit_id: outside ? undefined : form.visit_id,
				recipient: outside ? form.recipient : undefined,
				destination: given(form.destination),
				blood_group: form.blood_group as Schemas['BloodGroup'],
				rhesus: form.rhesus,
				crossmatch: form.crossmatch,
				received_by: form.received_by,
				bag_ids: chosen,
				exception: given(form.exception),
				note: given(form.note)
			}
		});
		busy = false;
		failure = error ? errorText(error) : null;
		if (failure) return;
		saved();
		onclose();
	}
</script>

<Dialog open title="Serahkan darah" size="lg" error={failure} {onclose}>
	<div class="grid gap-4">
		<label class="flex items-center gap-2 text-sm">
			<Checkbox bind:checked={outside} /> Untuk pasien fasilitas lain
		</label>
		{#if !outside}
			{#if patient}
				<p class="flex flex-wrap items-center justify-between gap-2 rounded-lg border px-4 py-2">
					<strong>{patient.full_name} · {patient.mrn}</strong>
					<Button size="sm" variant="ghost" onclick={() => (patient = null)}>Ganti pasien</Button>
				</p>
			{:else}
				<PatientSearch bind:q bind:results onpick={pick} onerror={(m) => (failure = m)} />
			{/if}
		{/if}
		<form class="grid gap-4 sm:grid-cols-2" onsubmit={save}>
			{#if outside}
				<Field label="Nama penerima" id="recipient">
					<Input id="recipient" required maxlength={200} bind:value={form.recipient} />
				</Field>
			{:else}
				<Field label="Kunjungan" id="visit_id">
					<Select id="visit_id" required bind:value={form.visit_id} disabled={!patient}>
						{#each visits as v (v.id)}
							<option value={v.id}>{formatDate(v.visit_date)} · {v.unit_name}</option>
						{:else}
							<option value="">{patient ? 'Tidak ada kunjungan' : 'Pilih pasien dulu'}</option>
						{/each}
					</Select>
				</Field>
			{/if}
			<Field label="Ruang atau rumah sakit tujuan (opsional)" id="destination">
				<Input id="destination" maxlength={200} bind:value={form.destination} />
			</Field>
			<GroupFields bind:form />
			<fieldset class="grid gap-2 rounded-lg border p-3 sm:col-span-2">
				<legend class="px-1 text-sm font-semibold">Kantong</legend>
				<div class="grid max-h-60 gap-2 overflow-y-auto">
					{#each sorted as b (b.id)}
						<label class="flex flex-wrap items-center gap-2 text-sm">
							<Checkbox
								checked={chosen.includes(b.id)}
								onCheckedChange={(on) => (chosen = toggle(chosen, b.id, on === true))}
							/>
							<strong>{groupText(b)}</strong>
							{b.component}, {b.number}
							<span class="text-muted-foreground">sampai {formatDate(b.expires_on)}</span>
							{#if form.blood_group && !same(b)}<Badge>Golongan lain</Badge>{/if}
						</label>
					{:else}
						<p class="text-sm text-muted-foreground">Tidak ada darah siap pakai di stok.</p>
					{/each}
				</div>
				<p class="text-sm">
					{chosen.length} kantong, <strong>{formatRupiah(String(total))}</strong>{outside
						? ''
						: ' masuk ke tagihan pasien'}
				</p>
			</fieldset>
			<Field label="Hasil crossmatch dan pemeriksa" id="crossmatch">
				<Input id="crossmatch" required maxlength={200} bind:value={form.crossmatch} />
			</Field>
			<Field label="Diterima oleh" id="received_by">
				<Input id="received_by" required maxlength={200} bind:value={form.received_by} />
			</Field>
			<Field
				label="Izin dokter (opsional)"
				id="exception"
				hint="Wajib bila golongan darah tidak cocok: siapa dokternya dan alasannya."
			>
				<Textarea id="exception" rows={2} maxlength={300} bind:value={form.exception} />
			</Field>
			<Field label="Catatan (opsional)" id="note">
				<Textarea id="note" rows={2} maxlength={500} bind:value={form.note} />
			</Field>
			<div class="sm:col-span-2">
				<FormActions
					label="Serahkan"
					loading={busy}
					disabled={!chosen.length || !form.blood_group || (!outside && !form.visit_id)}
					oncancel={onclose}
				/>
			</div>
		</form>
	</div>
</Dialog>
