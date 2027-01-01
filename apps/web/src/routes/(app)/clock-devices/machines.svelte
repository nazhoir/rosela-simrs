<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Attendance machines: registered by serial number, sending by themselves
     or read from a file. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatDateTime } from '@rosela/i18n';
	import {
		Alert,
		Button,
		Card,
		Checkbox,
		DataTable,
		Dialog,
		Field,
		Input,
		Table
	} from '@rosela/ui';
	import { api } from '#lib/api.js';
	import ActiveBadge from '#lib/components/active-badge.svelte';
	import FormActions from '#lib/components/form-actions.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import { given } from '#lib/forms.js';
	import { formatDate, today } from '#lib/format.js';
	import { session } from '#lib/session.svelte.js';

	type Machine = Schemas['ClockMachine'];
	/** A file goes up in parts, so that years of records fit. */
	const PART = 5000;
	const facility_id = session.facilityId!;
	let rows = $state<Machine[]>([]);
	let form = $state<{
		id: string;
		name: string;
		serial_number: string;
		network: string;
		since: string;
		is_active: boolean;
	} | null>(null);
	let reading = $state<Machine | null>(null);
	let file = $state<File | null>(null);
	let done = $state<string | null>(null);
	let failure = $state<string | null>(null);
	let busy = $state(false);

	async function load() {
		const { data, error } = await api.GET('/api/v1/facilities/{facility_id}/hr/clock/machines', {
			params: { path: { facility_id } }
		});
		rows = data?.items ?? [];
		failure = data ? null : errorText(error);
	}
	$effect(() => {
		void load();
	});

	function edit(m?: Machine) {
		failure = null;
		done = null;
		form = {
			id: m?.id ?? '',
			name: m?.name ?? '',
			serial_number: m?.serial_number ?? '',
			network: m?.network ?? '',
			since: m?.since ?? today(),
			is_active: m?.is_active ?? true
		};
	}

	async function save(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const { id, network, ...rest } = form!;
		const body = { ...rest, network: given(network) };
		const { data, error } = id
			? await api.PUT('/api/v1/facilities/{facility_id}/hr/clock/machines/{machine_id}', {
					params: { path: { facility_id, machine_id: id } },
					body
				})
			: await api.POST('/api/v1/facilities/{facility_id}/hr/clock/machines', {
					params: { path: { facility_id } },
					body
				});
		busy = false;
		failure = data ? null : errorText(error);
		if (!data) return;
		form = null;
		await load();
	}

	async function read(e: SubmitEvent) {
		e.preventDefault();
		if (!file) return;
		busy = true;
		const lines = (await file.text()).split(/\r?\n/).filter((l) => l.trim());
		const total = { added: 0, lines: 0, unreadable: 0 };
		for (let i = 0; i < Math.max(lines.length, 1); i += PART) {
			const { data, error } = await api.POST(
				'/api/v1/facilities/{facility_id}/hr/clock/machines/{machine_id}/log',
				{
					params: { path: { facility_id, machine_id: reading!.id } },
					body: { content: lines.slice(i, i + PART).join('\n') }
				}
			);
			failure = data ? null : errorText(error);
			if (!data) break;
			total.added += data.added;
			total.lines += data.lines;
			total.unreadable += data.unreadable;
		}
		busy = false;
		if (total.lines) {
			done = `${total.added} dari ${total.lines} scan baru masuk.`;
			if (total.unreadable) done += ` ${total.unreadable} baris tidak terbaca.`;
		}
		if (!failure) reading = null;
	}
</script>

{#if !form && !reading}<FormError message={failure} />{/if}
{#if done}<Alert tone="success">{done}</Alert>{/if}
<div class="flex justify-end"><Button onclick={() => edit()}>Tambah mesin</Button></div>
<Card>
	<DataTable
		columns={['Mesin', 'Nomor seri', 'Alamat', 'Dipakai sejak', 'Terakhir mengirim', 'Status', '']}
		{rows}
		empty="Belum ada mesin presensi."
	>
		{#snippet row(m)}
			<Table.Cell class="px-3 py-2 font-medium">{m.name}</Table.Cell>
			<Table.Cell class="px-3 py-2">{m.serial_number}</Table.Cell>
			<Table.Cell class="px-3 py-2">{m.network ?? 'Dari mana saja'}</Table.Cell>
			<Table.Cell class="px-3 py-2">{formatDate(m.since)}</Table.Cell>
			<Table.Cell class="px-3 py-2">
				{m.last_seen_at ? formatDateTime(m.last_seen_at) : 'Belum pernah'}
			</Table.Cell>
			<Table.Cell class="px-3 py-2"><ActiveBadge active={m.is_active} /></Table.Cell>
			<Table.Cell class="px-3 py-2">
				<div class="flex flex-wrap justify-end gap-1.5">
					<Button
						size="sm"
						variant="outline"
						onclick={() => {
							file = null;
							failure = null;
							done = null;
							reading = m;
						}}
					>
						Baca file
					</Button>
					<Button size="sm" variant="ghost" onclick={() => edit(m)}>Ubah</Button>
				</div>
			</Table.Cell>
		{/snippet}
	</DataTable>
</Card>
<Card title="Menyambungkan mesin">
	<ol class="grid list-decimal gap-1 pl-5 text-sm">
		<li>Daftarkan mesin di sini dengan nomor seri yang tertulis di menu informasinya.</li>
		<li>
			Di menu cloud atau ADMS mesin, isi alamat dan port server Rosela di jaringan dalam. Tanyakan
			ke petugas IT.
		</li>
		<li>Isi nomor setiap pegawai di Kartu dan nomor pegawai, sama seperti di mesin.</li>
	</ol>
	<p class="mt-2 text-sm text-muted-foreground">
		Mesin tanpa menu itu bisa memakai Baca file: salin catatan presensi ke USB, lalu pilih filenya.
	</p>
</Card>

{#if form}
	<Dialog
		open
		title={form.id ? 'Ubah mesin' : 'Tambah mesin'}
		error={failure}
		onclose={() => (form = null)}
	>
		<form class="grid gap-4" onsubmit={save}>
			<Field label="Nama" id="name">
				<Input
					id="name"
					required
					maxlength={100}
					placeholder="Pintu belakang"
					bind:value={form.name}
				/>
			</Field>
			<Field label="Nomor seri" id="serial_number">
				<Input id="serial_number" required maxlength={40} bind:value={form.serial_number} />
			</Field>
			<Field
				label="Alamat IP mesin (opsional)"
				id="network"
				hint="Misalnya 192.168.1.20 atau 192.168.1.0/24. Kiriman dari alamat lain ditolak."
			>
				<Input id="network" maxlength={60} bind:value={form.network} />
			</Field>
			<Field label="Dipakai sejak" id="since" hint="Catatan sebelum tanggal ini diabaikan.">
				<Input id="since" type="date" required bind:value={form.since} />
			</Field>
			<label class="flex items-center gap-2 text-sm">
				<Checkbox bind:checked={form.is_active} /> Mesin dipakai
			</label>
			<FormActions label="Simpan" loading={busy} oncancel={() => (form = null)} />
		</form>
	</Dialog>
{/if}
{#if reading}
	<Dialog
		open
		title={`Baca file dari ${reading.name}`}
		description="Scan yang sudah pernah masuk tidak dihitung dua kali."
		error={failure}
		onclose={() => (reading = null)}
	>
		<form class="grid gap-4" onsubmit={read}>
			<Field label="File catatan presensi" id="file" hint="Biasanya bernama attlog.dat.">
				<Input
					id="file"
					type="file"
					required
					accept=".dat,.txt,.csv,.log"
					onchange={(e: Event) => (file = (e.currentTarget as HTMLInputElement).files?.[0] ?? null)}
				/>
			</Field>
			<FormActions label="Baca" loading={busy} disabled={!file} oncancel={() => (reading = null)} />
		</form>
	</Dialog>
{/if}
