<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The signed-in employee's own attendance: clocking in and out against
     today's shift, upcoming shifts, recent attendance and leave. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
	import { Badge, Button, Card, Dialog, Field, Input, Select, Table, Textarea } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormActions from '#lib/components/form-actions.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import { formatDate, formatTime } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';
	import Payslips from './payslips.svelte';

	const facility_id = session.facilityId!;
	let data = $state<Schemas['MyAttendance'] | null>(null);
	let failure = $state<string | null>(null);
	let busy = $state(false);
	let asking = $state(false);
	let leave = $state<{
		kind: Schemas['LeaveKind'];
		first_day: string;
		last_day: string;
		reason: string;
	}>({ kind: 'annual', first_day: '', last_day: '', reason: '' });
	const tones: Record<Schemas['LeaveStatus'], 'neutral' | 'primary' | 'success' | 'danger'> = {
		pending: 'primary',
		approved: 'success',
		rejected: 'danger',
		cancelled: 'neutral'
	};

	async function load() {
		const res = await api.GET('/api/v1/facilities/{facility_id}/hr/me', {
			params: { path: { facility_id } }
		});
		if (res.data) data = res.data;
		else failure = errorText(res.error);
	}
	$effect(() => {
		void load();
	});

	const shiftOf = (id: string | null | undefined) => data?.shifts.find((s) => s.id === id);

	async function clock(direction: 'in' | 'out') {
		busy = true;
		const res =
			direction === 'in'
				? await api.POST('/api/v1/facilities/{facility_id}/hr/me/clock-in', {
						params: { path: { facility_id } },
						body: { source: 'web' }
					})
				: await api.POST('/api/v1/facilities/{facility_id}/hr/me/clock-out', {
						params: { path: { facility_id } }
					});
		busy = false;
		if (res.data) {
			failure = null;
			await load();
		} else failure = errorText(res.error);
	}

	function start() {
		failure = null;
		leave = { kind: 'annual', first_day: '', last_day: '', reason: '' };
		asking = true;
	}

	async function ask(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const res = await api.POST('/api/v1/facilities/{facility_id}/hr/me/leave', {
			params: { path: { facility_id } },
			body: leave
		});
		busy = false;
		if (res.data) {
			failure = null;
			asking = false;
			await load();
		} else failure = errorText(res.error);
	}

	async function cancel(id: string) {
		const res = await api.POST('/api/v1/facilities/{facility_id}/hr/me/leave/{leave_id}/cancel', {
			params: { path: { facility_id, leave_id: id } }
		});
		if (res.data) await load();
		else failure = errorText(res.error);
	}
</script>

<div>
	<h1 class="text-2xl font-extrabold">{t('nav.attendance')}</h1>
	{#if data}
		<p class="text-sm text-muted-foreground">
			{data.employee.full_name} · {data.employee.employee_number} · {data.employee.profession}
		</p>
	{/if}
</div>

<FormError message={asking ? null : failure} />

{#if data}
	<div class="grid gap-4 lg:grid-cols-2">
		<Card title="Hari ini, {formatDate(data.today)}">
			<div class="grid gap-3">
				<p class="text-sm">
					{#if data.today_shift}
						Shift <strong>{data.today_shift.code}</strong> · {data.today_shift.name} · {data
							.today_shift.starts_at} sampai {data.today_shift.ends_at}
					{:else}
						Tidak ada shift di jadwal dinas hari ini.
					{/if}
				</p>
				{#if data.open}
					<p class="text-sm">
						Masuk {formatTime(data.open.clock_in_at)}
						{#if data.open.late_minutes > 0}
							<Badge tone="danger">terlambat {data.open.late_minutes} menit</Badge>
						{/if}
					</p>
					<div><Button loading={busy} onclick={() => clock('out')}>Presensi pulang</Button></div>
				{:else}
					<div><Button loading={busy} onclick={() => clock('in')}>Presensi masuk</Button></div>
				{/if}
			</div>
		</Card>

		<Card title="Jadwal dinas dua minggu">
			<ul class="grid gap-1 text-sm">
				{#each data.upcoming as r (r.day)}
					<li>
						{formatDate(r.day)} · <strong>{shiftOf(r.shift_id)?.code}</strong>
						{shiftOf(r.shift_id)?.name} · {shiftOf(r.shift_id)?.starts_at} sampai
						{shiftOf(r.shift_id)?.ends_at}
					</li>
				{:else}
					<li class="text-muted-foreground">Belum ada jadwal.</li>
				{/each}
			</ul>
		</Card>

		<Card title="Presensi 30 hari terakhir">
			<Table.Root class="w-full text-sm">
				<Table.Header class="text-left text-xs text-muted-foreground">
					<Table.Row>
						<Table.Head class="py-1">Tanggal</Table.Head>
						<Table.Head class="py-1">Shift</Table.Head>
						<Table.Head class="py-1">Masuk</Table.Head>
						<Table.Head class="py-1">Pulang</Table.Head>
						<Table.Head class="py-1 text-right">Terlambat</Table.Head>
					</Table.Row>
				</Table.Header>
				<Table.Body>
					{#each data.recent as a (a.id)}
						<Table.Row class="border-t">
							<Table.Cell class="py-1">{formatDate(a.day)}</Table.Cell>
							<Table.Cell class="py-1">{a.shift_code ?? '-'}</Table.Cell>
							<Table.Cell class="py-1">{formatTime(a.clock_in_at)}</Table.Cell>
							<Table.Cell class="py-1">
								{a.clock_out_at ? formatTime(a.clock_out_at) : '-'}
							</Table.Cell>
							<Table.Cell class="py-1 text-right tabular-nums">
								{a.late_minutes ? `${a.late_minutes} menit` : ''}
							</Table.Cell>
						</Table.Row>
					{:else}
						<Table.Row>
							<Table.Cell class="py-2 text-muted-foreground" colspan={5}>
								Belum ada presensi.
							</Table.Cell>
						</Table.Row>
					{/each}
				</Table.Body>
			</Table.Root>
		</Card>

		<Card title="Cuti dan izin">
			{#snippet actions()}
				<Button size="sm" onclick={start}>Ajukan cuti atau izin</Button>
			{/snippet}
			<p class="mb-3 text-sm">
				Cuti tahunan {data.annual_leave.year}: sisa <strong>{data.annual_leave.remaining}</strong>
				dari {data.annual_leave.entitlement} hari
				{data.annual_leave.pending
					? `(${data.annual_leave.pending} hari menunggu persetujuan)`
					: ''}
			</p>
			<ul class="mt-4 grid gap-1 text-sm">
				{#each data.leave as l (l.id)}
					<li class="flex items-center justify-between gap-2">
						<span>
							{t(`hr.leave.kind.${l.kind}`)} · {formatDate(l.first_day)} sampai {formatDate(
								l.last_day
							)} · {l.days} hari
							<Badge tone={tones[l.status]}>{t(`hr.leave.status.${l.status}`)}</Badge>
							{#if l.decision_note}
								<span class="block text-xs text-muted-foreground">{l.decision_note}</span>
							{/if}
						</span>
						{#if l.status === 'pending' || (l.status === 'approved' && l.first_day > data.today)}
							<Button size="sm" variant="outline" onclick={() => cancel(l.id)}>Batalkan</Button>
						{/if}
					</li>
				{/each}
			</ul>
		</Card>
	</div>
	<Payslips />
{/if}

<Dialog
	bind:open={asking}
	title="Ajukan cuti atau izin"
	error={failure}
	onclose={() => (failure = null)}
>
	<form class="grid gap-3" onsubmit={ask}>
		<div class="grid gap-3 sm:grid-cols-3">
			<Field label="Jenis" id="leave-kind">
				<Select id="leave-kind" bind:value={leave.kind}>
					{#each ['annual', 'sick', 'permission', 'maternity', 'other'] as k (k)}
						<option value={k}>{t(`hr.leave.kind.${k}`)}</option>
					{/each}
				</Select>
			</Field>
			<Field label="Dari" id="leave-from">
				<Input id="leave-from" type="date" bind:value={leave.first_day} />
			</Field>
			<Field label="Sampai" id="leave-to">
				<Input id="leave-to" type="date" bind:value={leave.last_day} />
			</Field>
		</div>
		<Field label="Alasan" id="leave-reason">
			<Textarea id="leave-reason" rows={2} bind:value={leave.reason} />
		</Field>
		<FormActions
			label="Ajukan"
			loading={busy}
			disabled={!leave.first_day || !leave.last_day || !leave.reason}
			oncancel={() => (asking = false)}
		/>
	</form>
</Dialog>
