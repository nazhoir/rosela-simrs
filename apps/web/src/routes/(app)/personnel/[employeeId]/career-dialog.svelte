<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Adds a step in an employee's career. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
	import { Dialog, Field, Input, Select, Textarea } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import { today } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';
	import { rupiahInput } from '../../cashier/money.js';
	import { careerKinds } from './kinds.js';

	let {
		employee_id,
		onclose,
		saved
	}: {
		employee_id: string;
		onclose: () => void;
		saved: (person: Schemas['Personnel']) => void;
	} = $props();

	const titles: Record<Schemas['CareerKind'], string> = {
		position: 'Jabatan',
		education: 'Jenjang dan jurusan',
		pay_raise: 'Keterangan',
		training: 'Nama pelatihan',
		research: 'Judul kegiatan atau karya',
		award: 'Nama penghargaan',
		warning: 'Tingkat dan alasan'
	};
	const givers: Record<Schemas['CareerKind'], string> = {
		position: 'Ditetapkan oleh',
		education: 'Sekolah atau kampus',
		pay_raise: 'Ditetapkan oleh',
		training: 'Penyelenggara',
		research: 'Penyelenggara atau penerbit',
		award: 'Diberikan oleh',
		warning: 'Diberikan oleh'
	};
	let kind = $state<Schemas['CareerKind']>('position');
	let title = $state('');
	let given_by = $state('');
	let letter_no = $state('');
	let starts_on = $state(today());
	let ends_on = $state('');
	let amount = $state('');
	let note = $state('');
	let failure = $state<string | null>(null);
	let busy = $state(false);

	async function save(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const { data, error } = await api.POST(
			'/api/v1/facilities/{facility_id}/hr/personnel/{employee_id}/career',
			{
				params: { path: { facility_id: session.facilityId!, employee_id } },
				body: {
					kind,
					title,
					given_by: given_by || null,
					letter_no: letter_no || null,
					starts_on,
					ends_on: ends_on || null,
					amount: kind === 'pay_raise' ? rupiahInput(amount) || null : null,
					note: note || null
				}
			}
		);
		busy = false;
		failure = data ? null : errorText(error);
		if (!data) return;
		saved(data);
		onclose();
	}
</script>

<Dialog open title="Tambah riwayat" error={failure} {onclose}>
	<form class="grid gap-4" onsubmit={save}>
		<div class="grid gap-4 sm:grid-cols-2">
			<Field label="Jenis" id="career-kind">
				<Select id="career-kind" bind:value={kind}>
					{#each careerKinds as k (k)}<option value={k}>{t(`hr.career.${k}`)}</option>{/each}
				</Select>
			</Field>
			<Field label="Nomor surat (opsional)" id="career-letter">
				<Input id="career-letter" maxlength={100} bind:value={letter_no} />
			</Field>
			<Field label={titles[kind]} id="career-title">
				<Input id="career-title" maxlength={200} bind:value={title} required />
			</Field>
			<Field label="{givers[kind]} (opsional)" id="career-giver">
				<Input id="career-giver" maxlength={200} bind:value={given_by} />
			</Field>
			<Field label="Mulai atau tanggal" id="career-start">
				<Input id="career-start" type="date" bind:value={starts_on} required />
			</Field>
			<Field label="Selesai (opsional)" id="career-end">
				<Input id="career-end" type="date" min={starts_on} bind:value={ends_on} />
			</Field>
			{#if kind === 'pay_raise'}
				<Field label="Gaji baru (Rp)" id="career-amount">
					<Input id="career-amount" inputmode="decimal" bind:value={amount} />
				</Field>
			{/if}
		</div>
		<Field label="Catatan (opsional)" id="career-note">
			<Textarea id="career-note" rows={2} maxlength={1000} bind:value={note} />
		</Field>
		<FormActions loading={busy} disabled={!title.trim()} oncancel={onclose} />
	</form>
</Dialog>
