<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- One employee's file: personal data and position, the career, scanned
     papers, and what they get every month. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatRupiah, t } from '@rosela/i18n';
	import { Badge, Button, Card, Field, Select } from '@rosela/ui';
	import { page } from '$app/state';
	import { api } from '#lib/api.js';
	import Facts from '#lib/components/facts.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import ReasonDialog from '#lib/components/reason-dialog.svelte';
	import { formatDate } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';
	import PayLines from '../../payroll/pay-lines.svelte';
	import CareerDialog from './career-dialog.svelte';
	import Documents from './documents.svelte';
	import { careerKinds } from './kinds.js';
	import ProfileDialog from './profile-dialog.svelte';

	const facility_id = session.facilityId!;
	const canManage = session.can('hr.personnel.manage');
	const canPay = session.can('hr.payroll.manage');
	const employee_id = $derived(page.params.employeeId!);
	let person = $state<Schemas['Personnel'] | null>(null);
	let units = $state<Schemas['Unit'][]>([]);
	let items = $state<Schemas['PayLine'][] | null>(null);
	let kind = $state<Schemas['CareerKind'] | ''>('');
	let editing = $state<'profile' | 'career' | 'pay' | null>(null);
	let removing = $state<Schemas['CareerEntry'] | null>(null);
	let failure = $state<string | null>(null);

	const f = $derived(person?.profile);
	const day = (d: string | null | undefined) => (d ? formatDate(d) : null);
	const permit = (no?: string | null, until?: string | null) =>
		[no, until && `sampai ${formatDate(until)}`].filter(Boolean).join(', ');
	const total = (of: Schemas['PayKind']) =>
		(items ?? []).filter((l) => l.kind === of).reduce((s, l) => s + Number(l.amount), 0);

	async function load() {
		const path = { facility_id, employee_id };
		const { data, error } = await api.GET(
			'/api/v1/facilities/{facility_id}/hr/personnel/{employee_id}',
			{ params: { path } }
		);
		person = data ?? null;
		failure = data ? null : errorText(error);
		if (!canPay) return;
		const pay = await api.GET(
			'/api/v1/facilities/{facility_id}/hr/personnel/{employee_id}/pay-items',
			{ params: { path } }
		);
		items = pay.data?.items ?? null;
	}
	$effect(() => {
		void employee_id;
		void load();
	});
	$effect(() => {
		api
			.GET('/api/v1/facilities/{facility_id}/units', { params: { path: { facility_id } } })
			.then(({ data }) => (units = data?.items ?? []));
	});

	async function remove(reason: string) {
		const { error } = await api.POST(
			'/api/v1/facilities/{facility_id}/hr/career/{career_id}/remove',
			{ params: { path: { facility_id, career_id: removing!.id } }, body: { reason } }
		);
		if (error) return errorText(error);
		await load();
		return null;
	}

	async function savePay(lines: Schemas['PayLine'][]) {
		const { data, error } = await api.PUT(
			'/api/v1/facilities/{facility_id}/hr/personnel/{employee_id}/pay-items',
			{ params: { path: { facility_id, employee_id } }, body: { items: lines } }
		);
		if (!data) return errorText(error);
		items = data.items;
		return null;
	}
</script>

<FormError message={failure} />
{#if person && f}
	<div class="flex flex-wrap items-start justify-between gap-3">
		<div>
			<h1 class="text-2xl font-extrabold">{person.full_name}</h1>
			<p class="text-sm text-muted-foreground">
				{person.employee_number} · {person.profession}
				{#if !person.is_active}<Badge tone="neutral">Nonaktif</Badge>{/if}
			</p>
		</div>
		{#if canManage}
			<Button variant="outline" onclick={() => (editing = 'profile')}>Ubah data</Button>
		{/if}
	</div>

	<Card title="Pekerjaan">
		<Facts
			items={[
				['Unit', units.find((u) => u.id === f.unit_id)?.name],
				['Bidang', f.division],
				['Jabatan', f.position],
				['Kelompok jabatan', f.position_group],
				['Jenjang jabatan', f.position_level],
				['Status kerja', f.employment && t(`hr.employment.${f.employment}`)],
				['Mulai bekerja', day(f.joined_on)],
				['Berhenti', day(f.left_on)],
				['STR', permit(f.registration_no, f.registration_until)],
				['SIP', permit(f.licence_no, f.licence_until)],
				['Risiko kerja', f.risk_group],
				['Peran saat darurat', f.emergency_group]
			]}
		/>
	</Card>
	<Card title="Data diri">
		<Facts
			items={[
				['Jenis kelamin', f.sex && t(`sex.${f.sex}`)],
				['Tempat lahir', f.birth_place],
				['Tanggal lahir', day(f.birth_date)],
				['Pendidikan terakhir', f.education && t(`hr.education.${f.education}`)],
				['Status pajak', f.tax_status && t(`hr.tax.${f.tax_status}`)],
				['Telepon', f.phone],
				['Email', f.email],
				['Alamat', f.address],
				['Catatan', f.note]
			]}
		/>
	</Card>

	<Card title="Riwayat" contentClass="grid gap-3">
		<div class="flex flex-wrap items-end justify-between gap-3">
			<Field label="Jenis" id="career-filter">
				<Select id="career-filter" bind:value={kind}>
					<option value="">Semua</option>
					{#each careerKinds as k (k)}<option value={k}>{t(`hr.career.${k}`)}</option>{/each}
				</Select>
			</Field>
			{#if canManage}
				<Button size="sm" onclick={() => (editing = 'career')}>Tambah riwayat</Button>
			{/if}
		</div>
		<ul class="grid gap-2 text-sm">
			{#each person.career.filter((c) => !kind || c.kind === kind) as c (c.id)}
				<li class="flex flex-wrap items-start justify-between gap-2 rounded-lg border px-3 py-2">
					<div class="min-w-0">
						<p class="font-medium">
							{c.title}
							<Badge tone={c.kind === 'warning' ? 'danger' : 'neutral'}>
								{t(`hr.career.${c.kind}`)}
							</Badge>
						</p>
						<p class="text-xs text-muted-foreground">
							{[
								formatDate(c.starts_on) + (c.ends_on ? ` sampai ${formatDate(c.ends_on)}` : ''),
								c.given_by,
								c.letter_no,
								c.amount && formatRupiah(c.amount)
							]
								.filter(Boolean)
								.join(' · ')}
						</p>
						{#if c.note}<p class="whitespace-pre-line">{c.note}</p>{/if}
					</div>
					{#if canManage}
						<Button size="sm" variant="ghost" onclick={() => (removing = c)}>Hapus</Button>
					{/if}
				</li>
			{:else}
				<li class="text-muted-foreground">Belum ada riwayat.</li>
			{/each}
		</ul>
	</Card>

	<Documents {employee_id} documents={person.documents} changed={load} />

	{#if items}
		<Card title="Komponen gaji" contentClass="grid gap-3">
			<ul class="grid gap-1 text-sm">
				{#each items as l, i (i)}
					<li class="flex justify-between gap-4">
						<span>
							{l.name}
							{#if l.kind === 'deduction'}
								<span class="text-muted-foreground">({t('hr.pay.deduction').toLowerCase()})</span>
							{/if}
						</span>
						<span class="tabular-nums">
							{l.kind === 'deduction' ? '-' : ''}{formatRupiah(l.amount)}
						</span>
					</li>
				{:else}
					<li class="text-muted-foreground">
						Belum diisi. Pegawai tanpa komponen gaji tidak masuk daftar gaji.
					</li>
				{/each}
			</ul>
			{#if items.length}
				<p class="flex justify-between gap-4 border-t pt-2 font-bold">
					<span>Diterima per bulan</span>
					<span class="tabular-nums">
						{formatRupiah((total('earning') - total('deduction')).toFixed(2))}
					</span>
				</p>
			{/if}
			<div>
				<Button size="sm" variant="outline" onclick={() => (editing = 'pay')}>
					Ubah komponen gaji
				</Button>
			</div>
		</Card>
	{/if}

	{#if editing === 'profile'}
		<ProfileDialog
			{employee_id}
			profile={f}
			{units}
			onclose={() => (editing = null)}
			saved={(p) => (person = p)}
		/>
	{:else if editing === 'career'}
		<CareerDialog {employee_id} onclose={() => (editing = null)} saved={(p) => (person = p)} />
	{:else if editing === 'pay'}
		<PayLines
			title="Komponen gaji {person.full_name}"
			description="Dipakai setiap kali daftar gaji baru dibuat. Daftar yang sudah ada tidak berubah."
			lines={items ?? []}
			save={savePay}
			onclose={() => (editing = null)}
		/>
	{/if}
	{#if removing}
		<ReasonDialog
			title="Hapus riwayat"
			description="{removing.title}. Alasannya tersimpan."
			label="Hapus riwayat"
			act={remove}
			onclose={() => (removing = null)}
		/>
	{/if}
{/if}
