<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Human resources: the weekly duty roster, attendance with corrections,
     leave requests to decide, the monthly recap, shifts and the annual
     leave entitlement. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
	import { Badge, Button, Card, Checkbox, Dialog, Field, Input, Select, Table } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import { formatDate, formatTime, today } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';

	type View = 'roster' | 'attendance' | 'leave' | 'recap' | 'shifts';
	const facility_id = session.facilityId!;
	const can = {
		manage: session.can('hr.roster.manage'),
		approve: session.can('hr.leave.approve')
	};
	const addDays = (day: string, n: number) =>
		new Date(Date.parse(`${day}T00:00:00Z`) + n * 86_400_000).toISOString().slice(0, 10);
	const weekStart = (day: string) => {
		const d = new Date(`${day}T00:00:00Z`);
		return addDays(day, -((d.getUTCDay() + 6) % 7));
	};

	let view = $state<View>('roster');
	let failure = $state<string | null>(null);
	let busy = $state(false);

	// ----- roster ------------------------------------------------------------------
	let from = $state(weekStart(today()));
	const days = $derived(Array.from({ length: 7 }, (_, i) => addDays(from, i)));
	let roster = $state<Schemas['Roster'] | null>(null);
	async function loadRoster() {
		const res = await api.GET('/api/v1/facilities/{facility_id}/hr/roster', {
			params: { path: { facility_id }, query: { from, to: addDays(from, 6) } }
		});
		if (res.data) roster = res.data;
		else failure = errorText(res.error);
	}
	const cell = (employee: string, day: string) =>
		roster?.entries.find((e) => e.employee_id === employee && e.day === day)?.shift_id ?? '';
	const onLeave = (employee: string, day: string) =>
		roster?.leave.find(
			(l) => l.employee_id === employee && l.first_day <= day && l.last_day >= day
		);
	async function setCell(employee_id: string, day: string, shift: string) {
		const res = await api.PUT('/api/v1/facilities/{facility_id}/hr/roster', {
			params: { path: { facility_id } },
			body: { entries: [{ employee_id, day, shift_id: shift === '' ? null : shift }] }
		});
		if (res.data) {
			failure = null;
			await loadRoster();
		} else failure = errorText(res.error);
	}
	async function copyLastWeek() {
		if (!roster) return;
		busy = true;
		const prev = await api.GET('/api/v1/facilities/{facility_id}/hr/roster', {
			params: { path: { facility_id }, query: { from: addDays(from, -7), to: addDays(from, -1) } }
		});
		const entries = (prev.data?.entries ?? []).map((e) => ({ ...e, day: addDays(e.day, 7) }));
		if (entries.length > 0) {
			const res = await api.PUT('/api/v1/facilities/{facility_id}/hr/roster', {
				params: { path: { facility_id } },
				body: { entries }
			});
			if (!res.data) failure = errorText(res.error);
		}
		busy = false;
		await loadRoster();
	}

	// ----- attendance ---------------------------------------------------------------
	let attFrom = $state(addDays(today(), -6));
	let attTo = $state(today());
	let attendance = $state<Schemas['Attendance'][]>([]);
	let fixing = $state<{ id: string; clock_in: string; clock_out: string; reason: string } | null>(
		null
	);
	async function loadAttendance() {
		const res = await api.GET('/api/v1/facilities/{facility_id}/hr/attendance', {
			params: { path: { facility_id }, query: { from: attFrom, to: attTo } }
		});
		if (res.data) attendance = res.data.items;
		else failure = errorText(res.error);
	}
	const local = (iso: string | null | undefined) =>
		iso
			? new Date(iso)
					.toLocaleString('sv-SE', { timeZone: 'Asia/Jakarta' })
					.replace(' ', 'T')
					.slice(0, 16)
			: '';
	async function saveFix(e: SubmitEvent) {
		e.preventDefault();
		if (!fixing) return;
		busy = true;
		const res = await api.PUT('/api/v1/facilities/{facility_id}/hr/attendance/{attendance_id}', {
			params: { path: { facility_id, attendance_id: fixing.id } },
			body: {
				clock_in_at: new Date(`${fixing.clock_in}:00+07:00`).toISOString(),
				clock_out_at: new Date(`${fixing.clock_out}:00+07:00`).toISOString(),
				reason: fixing.reason
			}
		});
		busy = false;
		if (res.data) {
			fixing = null;
			failure = null;
			await loadAttendance();
		} else failure = errorText(res.error);
	}

	// ----- leave --------------------------------------------------------------------
	let leaveStatus = $state<Schemas['LeaveStatus']>('pending');
	let leaves = $state<Schemas['Leave'][]>([]);
	let notes = $state<Record<string, string>>({});
	async function loadLeave() {
		const res = await api.GET('/api/v1/facilities/{facility_id}/hr/leave', {
			params: { path: { facility_id }, query: { status: leaveStatus } }
		});
		if (res.data) leaves = res.data.items;
		else failure = errorText(res.error);
	}
	async function decide(id: string, approve: boolean) {
		const res = await api.POST('/api/v1/facilities/{facility_id}/hr/leave/{leave_id}/decide', {
			params: { path: { facility_id, leave_id: id } },
			body: { approve, note: notes[id] || undefined }
		});
		if (res.data) {
			failure = null;
			await loadLeave();
		} else failure = errorText(res.error);
	}

	// ----- recap --------------------------------------------------------------------
	let month = $state(today().slice(0, 7));
	let recap = $state<Schemas['AttendanceRecap'] | null>(null);
	async function loadRecap() {
		const res = await api.GET('/api/v1/facilities/{facility_id}/hr/recap', {
			params: { path: { facility_id }, query: { month } }
		});
		if (res.data) recap = res.data;
		else failure = errorText(res.error);
	}

	// ----- shifts and settings --------------------------------------------------------
	let shifts = $state<Schemas['Shift'][]>([]);
	let shifting = $state(false);
	const emptyShift = {
		id: '',
		code: '',
		name: '',
		starts_at: '07:00',
		ends_at: '14:00',
		grace_minutes: 0,
		is_active: true
	};
	let shiftForm = $state({ ...emptyShift });
	function startShift(s?: Schemas['Shift']) {
		failure = null;
		shiftForm = s ? { ...s } : { ...emptyShift };
		shifting = true;
	}
	let annualDays = $state(12);
	async function loadShifts() {
		const [s, h] = await Promise.all([
			api.GET('/api/v1/facilities/{facility_id}/hr/shifts', { params: { path: { facility_id } } }),
			api.GET('/api/v1/facilities/{facility_id}/hr/settings', { params: { path: { facility_id } } })
		]);
		shifts = s.data?.items ?? [];
		if (h.data) annualDays = h.data.annual_leave_days;
	}
	async function saveShift(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const { id, ...body } = shiftForm;
		const payload = { ...body, grace_minutes: Number(body.grace_minutes) };
		const res = id
			? await api.PUT('/api/v1/facilities/{facility_id}/hr/shifts/{shift_id}', {
					params: { path: { facility_id, shift_id: id } },
					body: payload
				})
			: await api.POST('/api/v1/facilities/{facility_id}/hr/shifts', {
					params: { path: { facility_id } },
					body: payload
				});
		busy = false;
		if (res.data) {
			failure = null;
			shifting = false;
			await loadShifts();
		} else failure = errorText(res.error);
	}
	async function saveAnnual() {
		const res = await api.PUT('/api/v1/facilities/{facility_id}/hr/settings', {
			params: { path: { facility_id } },
			body: { annual_leave_days: Number(annualDays) }
		});
		failure = res.data ? null : errorText(res.error);
	}

	$effect(() => {
		failure = null;
		if (view === 'roster') {
			void from;
			void loadRoster();
		} else if (view === 'attendance') {
			void attFrom;
			void attTo;
			void loadAttendance();
		} else if (view === 'leave') {
			void leaveStatus;
			void loadLeave();
		} else if (view === 'recap') {
			void month;
			void loadRecap();
		} else void loadShifts();
	});

	const views: { key: View; label: string }[] = [
		{ key: 'roster', label: 'Jadwal dinas' },
		{ key: 'attendance', label: 'Presensi' },
		{ key: 'leave', label: 'Cuti' },
		{ key: 'recap', label: 'Rekap bulanan' },
		{ key: 'shifts', label: 'Shift' }
	];
	const weekday = (day: string) =>
		new Date(`${day}T00:00:00Z`).toLocaleDateString('id-ID', { weekday: 'short', timeZone: 'UTC' });
</script>

<div class="flex flex-wrap items-end justify-between gap-4">
	<div>
		<h1 class="text-2xl font-extrabold">{t('nav.hr')}</h1>
		<p class="text-sm text-muted-foreground">Jadwal dinas, presensi dan cuti pegawai.</p>
	</div>
	<div class="flex flex-wrap gap-1.5">
		{#each views as v (v.key)}
			<Button
				size="sm"
				variant={view === v.key ? 'default' : 'outline'}
				onclick={() => (view = v.key)}
			>
				{v.label}
			</Button>
		{/each}
	</div>
</div>

<FormError message={fixing || shifting ? null : failure} />

{#if view === 'roster'}
	<div class="flex flex-wrap items-end gap-2">
		<Button variant="outline" size="sm" onclick={() => (from = addDays(from, -7))}>
			Minggu lalu
		</Button>
		<Field label="Mulai" id="week"><Input id="week" type="date" bind:value={from} /></Field>
		<Button variant="outline" size="sm" onclick={() => (from = addDays(from, 7))}>
			Minggu depan
		</Button>
		{#if can.manage}
			<Button variant="outline" size="sm" loading={busy} onclick={copyLastWeek}>
				Salin dari minggu lalu
			</Button>
		{/if}
	</div>
	{#if roster}
		<Card title="Jadwal dinas {formatDate(roster.from)} sampai {formatDate(roster.to)}">
			<div class="overflow-x-auto">
				<Table.Root class="w-full text-sm">
					<Table.Header class="text-left text-xs text-muted-foreground">
						<Table.Row>
							<Table.Head class="px-2 py-1">Pegawai</Table.Head>
							{#each days as d (d)}
								<Table.Head class="px-2 py-1">{weekday(d)} {d.slice(8)}</Table.Head>
							{/each}
						</Table.Row>
					</Table.Header>
					<Table.Body>
						{#each roster.staff as s (s.id)}
							<Table.Row class="border-t">
								<Table.Cell class="px-2 py-1">
									{s.full_name}
									<span class="block text-xs text-muted-foreground">{s.profession}</span>
								</Table.Cell>
								{#each days as d (d)}
									<Table.Cell class="px-1 py-1">
										{#if onLeave(s.id, d)}
											<Badge tone="primary">{t(`hr.leave.kind.${onLeave(s.id, d)!.kind}`)}</Badge>
										{:else if can.manage}
											<Select
												aria-label="Shift {s.full_name} {d}"
												value={cell(s.id, d)}
												onchange={(e) => setCell(s.id, d, (e.target as HTMLSelectElement).value)}
											>
												<option value="">-</option>
												{#each roster.shifts.filter((x) => x.is_active) as x (x.id)}
													<option value={x.id}>{x.code}</option>
												{/each}
											</Select>
										{:else}
											{roster.shifts.find((x) => x.id === cell(s.id, d))?.code ?? '-'}
										{/if}
									</Table.Cell>
								{/each}
							</Table.Row>
						{/each}
					</Table.Body>
				</Table.Root>
			</div>
		</Card>
	{/if}
{:else if view === 'attendance'}
	<div class="flex flex-wrap items-end gap-3">
		<Field label="Dari" id="att-from">
			<Input id="att-from" type="date" bind:value={attFrom} />
		</Field>
		<Field label="Sampai" id="att-to"><Input id="att-to" type="date" bind:value={attTo} /></Field>
	</div>
	<Card title="Presensi">
		<Table.Root class="w-full text-sm">
			<Table.Header class="text-left text-xs text-muted-foreground">
				<Table.Row>
					<Table.Head class="px-2 py-1">Tanggal</Table.Head>
					<Table.Head class="px-2 py-1">Pegawai</Table.Head>
					<Table.Head class="px-2 py-1">Shift</Table.Head>
					<Table.Head class="px-2 py-1">Masuk</Table.Head>
					<Table.Head class="px-2 py-1">Pulang</Table.Head>
					<Table.Head class="px-2 py-1 text-right">Terlambat</Table.Head>
					<Table.Head class="px-2 py-1 text-right">Pulang cepat</Table.Head>
					<Table.Head class="px-2 py-1"></Table.Head>
				</Table.Row>
			</Table.Header>
			<Table.Body>
				{#each attendance as a (a.id)}
					<Table.Row class="border-t">
						<Table.Cell class="px-2 py-1">{formatDate(a.day)}</Table.Cell>
						<Table.Cell class="px-2 py-1">{a.employee_name}</Table.Cell>
						<Table.Cell class="px-2 py-1">{a.shift_code ?? '-'}</Table.Cell>
						<Table.Cell class="px-2 py-1">{formatTime(a.clock_in_at)}</Table.Cell>
						<Table.Cell class="px-2 py-1">
							{a.clock_out_at ? formatTime(a.clock_out_at) : '-'}
						</Table.Cell>
						<Table.Cell class="px-2 py-1 text-right tabular-nums">
							{a.late_minutes || ''}
						</Table.Cell>
						<Table.Cell class="px-2 py-1 text-right tabular-nums">
							{a.early_minutes || ''}
						</Table.Cell>
						<Table.Cell class="px-2 py-1 text-right">
							{#if a.correction}<Badge tone="neutral">dikoreksi</Badge>{/if}
							{#if can.approve}
								<Button
									size="sm"
									variant="outline"
									onclick={() => {
										failure = null;
										fixing = {
											id: a.id,
											clock_in: local(a.clock_in_at),
											clock_out: local(a.clock_out_at ?? a.clock_in_at),
											reason: ''
										};
									}}
								>
									Koreksi
								</Button>
							{/if}
						</Table.Cell>
					</Table.Row>
				{:else}
					<Table.Row>
						<Table.Cell class="px-2 py-2 text-muted-foreground" colspan={8}>
							Belum ada presensi.
						</Table.Cell>
					</Table.Row>
				{/each}
			</Table.Body>
		</Table.Root>
	</Card>
{:else if view === 'leave'}
	<div class="flex flex-wrap gap-1.5">
		{#each ['pending', 'approved', 'rejected', 'cancelled'] as s (s)}
			<Button
				size="sm"
				variant={leaveStatus === s ? 'default' : 'outline'}
				onclick={() => (leaveStatus = s as Schemas['LeaveStatus'])}
			>
				{t(`hr.leave.status.${s}`)}
			</Button>
		{/each}
	</div>
	<Card title="Pengajuan cuti">
		<ul class="grid gap-2 text-sm">
			{#each leaves as l (l.id)}
				<li class="grid gap-2 rounded-md border p-3 sm:grid-cols-[1fr_auto]">
					<div>
						<strong>{l.employee_name}</strong> · {t(`hr.leave.kind.${l.kind}`)} · {formatDate(
							l.first_day
						)} sampai {formatDate(l.last_day)} · {l.days} hari
						<span class="block text-muted-foreground">{l.reason}</span>
						{#if l.decided_by_name}
							<span class="block text-xs text-muted-foreground">
								{t(`hr.leave.status.${l.status}`)} oleh {l.decided_by_name}
								{l.decision_note ? `· ${l.decision_note}` : ''}
							</span>
						{/if}
					</div>
					{#if can.approve && l.status === 'pending'}
						<div class="flex flex-wrap items-end gap-2">
							<Input aria-label="Catatan" placeholder="Catatan" bind:value={notes[l.id]} />
							<Button size="sm" onclick={() => decide(l.id, true)}>Setujui</Button>
							<Button size="sm" variant="outline" onclick={() => decide(l.id, false)}>Tolak</Button>
						</div>
					{/if}
				</li>
			{:else}
				<li class="text-muted-foreground">Tidak ada pengajuan.</li>
			{/each}
		</ul>
	</Card>
{:else if view === 'recap'}
	<Field label="Bulan" id="month"><Input id="month" type="month" bind:value={month} /></Field>
	{#if recap}
		<Card title="Rekap presensi sampai {formatDate(recap.until)}">
			<Table.Root class="w-full text-sm">
				<Table.Header class="text-left text-xs text-muted-foreground">
					<Table.Row>
						<Table.Head class="px-2 py-1">Pegawai</Table.Head>
						<Table.Head class="px-2 py-1 text-right">Jadwal</Table.Head>
						<Table.Head class="px-2 py-1 text-right">Hadir</Table.Head>
						<Table.Head class="px-2 py-1 text-right">Tidak hadir</Table.Head>
						<Table.Head class="px-2 py-1 text-right">Cuti</Table.Head>
						<Table.Head class="px-2 py-1 text-right">Terlambat (kali)</Table.Head>
						<Table.Head class="px-2 py-1 text-right">Terlambat (menit)</Table.Head>
						<Table.Head class="px-2 py-1 text-right">Pulang cepat (menit)</Table.Head>
					</Table.Row>
				</Table.Header>
				<Table.Body>
					{#each recap.rows as r (r.employee.id)}
						<Table.Row class="border-t">
							<Table.Cell class="px-2 py-1">{r.employee.full_name}</Table.Cell>
							<Table.Cell class="px-2 py-1 text-right tabular-nums">{r.rostered}</Table.Cell>
							<Table.Cell class="px-2 py-1 text-right tabular-nums">{r.present}</Table.Cell>
							<Table.Cell
								class="px-2 py-1 text-right tabular-nums {r.absent ? 'text-destructive' : ''}"
							>
								{r.absent}
							</Table.Cell>
							<Table.Cell class="px-2 py-1 text-right tabular-nums">{r.on_leave}</Table.Cell>
							<Table.Cell class="px-2 py-1 text-right tabular-nums">{r.late_count}</Table.Cell>
							<Table.Cell class="px-2 py-1 text-right tabular-nums">{r.late_minutes}</Table.Cell>
							<Table.Cell class="px-2 py-1 text-right tabular-nums">{r.early_minutes}</Table.Cell>
						</Table.Row>
					{/each}
				</Table.Body>
			</Table.Root>
		</Card>
	{/if}
{:else}
	<div class="grid gap-4 lg:grid-cols-2">
		<Card title="Shift">
			{#snippet actions()}
				{#if can.manage}
					<Button size="sm" onclick={() => startShift()}>Tambah shift</Button>
				{/if}
			{/snippet}
			<ul class="grid gap-1 text-sm">
				{#each shifts as s (s.id)}
					<li>
						<Button
							variant="ghost"
							type="button"
							class="h-auto justify-stretch text-left font-normal whitespace-normal w-full rounded-md px-2 py-1 text-left hover:bg-muted"
							disabled={!can.manage}
							onclick={() => startShift(s)}
						>
							<strong>{s.code}</strong> · {s.name} · {s.starts_at} sampai {s.ends_at}
							{s.grace_minutes ? `· toleransi ${s.grace_minutes} menit` : ''}
							{s.is_active ? '' : '· tidak aktif'}
						</Button>
					</li>
				{:else}
					<li class="text-muted-foreground">Belum ada shift.</li>
				{/each}
			</ul>
		</Card>
		{#if can.approve}
			<Card title="Jatah cuti tahunan">
				<div class="flex items-end gap-2">
					<Field label="Hari per tahun" id="annual">
						<Input id="annual" type="number" min="0" max="60" bind:value={annualDays} />
					</Field>
					<Button variant="outline" onclick={saveAnnual}>Simpan</Button>
				</div>
			</Card>
		{/if}
	</div>
{/if}

<Dialog
	open={!!fixing}
	title="Koreksi presensi"
	error={failure}
	onclose={() => {
		fixing = null;
		failure = null;
	}}
>
	{#if fixing}
		<form class="grid gap-4" onsubmit={saveFix}>
			<div class="grid gap-4 sm:grid-cols-2">
				<Field label="Masuk" id="fix-in">
					<Input id="fix-in" type="datetime-local" bind:value={fixing.clock_in} />
				</Field>
				<Field label="Pulang" id="fix-out">
					<Input id="fix-out" type="datetime-local" bind:value={fixing.clock_out} />
				</Field>
				<Field label="Alasan" id="fix-reason">
					<Input id="fix-reason" bind:value={fixing.reason} />
				</Field>
			</div>
			<FormActions loading={busy} disabled={!fixing.reason} oncancel={() => (fixing = null)} />
		</form>
	{/if}
</Dialog>

<Dialog
	bind:open={shifting}
	title={shiftForm.id ? 'Ubah shift' : 'Shift baru'}
	error={failure}
	onclose={() => (failure = null)}
>
	<form class="grid gap-3" onsubmit={saveShift}>
		<div class="grid gap-3 sm:grid-cols-2">
			<Field label="Kode" id="shift-code">
				<Input id="shift-code" bind:value={shiftForm.code} />
			</Field>
			<Field label="Nama" id="shift-name">
				<Input id="shift-name" bind:value={shiftForm.name} />
			</Field>
			<Field label="Mulai" id="shift-start">
				<Input id="shift-start" type="time" bind:value={shiftForm.starts_at} />
			</Field>
			<Field label="Selesai" id="shift-end">
				<Input id="shift-end" type="time" bind:value={shiftForm.ends_at} />
			</Field>
			<Field label="Toleransi terlambat (menit)" id="shift-grace">
				<Input
					id="shift-grace"
					type="number"
					min="0"
					max="120"
					bind:value={shiftForm.grace_minutes}
				/>
			</Field>
		</div>
		<label class="flex items-center gap-2 text-sm">
			<Checkbox bind:checked={shiftForm.is_active} /> Aktif
		</label>
		<FormActions loading={busy} oncancel={() => (shifting = false)} />
	</form>
</Dialog>
