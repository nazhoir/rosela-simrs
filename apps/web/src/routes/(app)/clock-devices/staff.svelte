<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The card and the machine number of each employee, and cards to print. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, formatDateTime } from '@rosela/i18n';
	import { Alert, Button, Card, DataTable, Dialog, Field, Input, Select, Table } from '@rosela/ui';
	import { tick } from 'svelte';
	import { api } from '#lib/api.js';
	import Barcode from '#lib/components/barcode.svelte';
	import FormActions from '#lib/components/form-actions.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import { given } from '#lib/forms.js';
	import { session } from '#lib/session.svelte.js';

	type Person = Schemas['ClockIdentity'];
	const facility_id = session.facilityId!;
	const facility = session.facility?.facility.name ?? '';
	let people = $state<Person[]>([]);
	let unknown = $state<Schemas['UnknownPin'][]>([]);
	let owners = $state<Record<string, string>>({});
	let q = $state('');
	let editing = $state<Person | null>(null);
	let pin = $state('');
	let printing = $state<Person[]>([]);
	let failure = $state<string | null>(null);
	let busy = $state(false);

	const shown = $derived(
		people.filter((p) =>
			`${p.full_name} ${p.employee_number} ${p.machine_pin ?? ''}`
				.toLowerCase()
				.includes(q.trim().toLowerCase())
		)
	);
	const withCard = $derived(shown.filter((p) => p.card_code));

	async function load() {
		const params = { params: { path: { facility_id } } };
		const [a, b] = await Promise.all([
			api.GET('/api/v1/facilities/{facility_id}/hr/clock/staff', params),
			api.GET('/api/v1/facilities/{facility_id}/hr/clock/unknown-pins', params)
		]);
		people = a.data?.items ?? [];
		unknown = b.data?.items ?? [];
		failure = a.data ? null : errorText(a.error);
	}
	$effect(() => {
		void load();
	});

	const put = (p: Person) =>
		(people = people.map((x) => (x.employee_id === p.employee_id ? p : x)));

	async function card(p: Person, issue: boolean) {
		const ask = issue
			? `Buat kartu baru untuk ${p.full_name}? Kartu lama langsung tidak berlaku.`
			: `Cabut kartu ${p.full_name}?`;
		if (p.card_code && !confirm(ask)) return;
		const { data, error } = await api.POST(
			'/api/v1/facilities/{facility_id}/hr/clock/staff/{employee_id}/card',
			{ params: { path: { facility_id, employee_id: p.employee_id } }, body: { issue } }
		);
		failure = data ? null : errorText(error);
		if (data) put(data);
	}

	async function setPin(employee_id: string, machine_pin: string | undefined) {
		busy = true;
		const { data, error } = await api.PUT(
			'/api/v1/facilities/{facility_id}/hr/clock/staff/{employee_id}/pin',
			{ params: { path: { facility_id, employee_id } }, body: { machine_pin } }
		);
		busy = false;
		failure = data ? null : errorText(error);
		if (!data) return;
		editing = null;
		await load();
	}

	function save(e: SubmitEvent) {
		e.preventDefault();
		void setPin(editing!.employee_id, given(pin));
	}

	async function print(list: Person[]) {
		printing = list;
		await tick();
		window.print();
	}
</script>

<div class="grid gap-4 print:hidden">
	{#if !editing}<FormError message={failure} />{/if}
	{#if unknown.length}
		<Card title="Nomor yang belum dikenal">
			<Alert>
				Mesin mengirim nomor ini, tetapi belum ada pegawainya. Setelah dipilih, scan yang sudah
				masuk ikut dihitung.
			</Alert>
			<DataTable columns={['Nomor di mesin', 'Scan', 'Terakhir', 'Pegawai', '']} rows={unknown}>
				{#snippet row(u)}
					<Table.Cell class="px-3 py-2 font-medium tabular-nums">{u.pin}</Table.Cell>
					<Table.Cell class="px-3 py-2 tabular-nums">{u.punches}</Table.Cell>
					<Table.Cell class="px-3 py-2">{formatDateTime(u.last_at)}</Table.Cell>
					<Table.Cell class="px-3 py-2">
						<Select aria-label={`Pegawai untuk nomor ${u.pin}`} bind:value={owners[u.pin]}>
							<option value="">Pilih pegawai</option>
							{#each people.filter((p) => !p.machine_pin) as p (p.employee_id)}
								<option value={p.employee_id}>{p.full_name}</option>
							{/each}
						</Select>
					</Table.Cell>
					<Table.Cell class="px-3 py-2 text-right">
						<Button
							size="sm"
							disabled={!owners[u.pin] || busy}
							onclick={() => setPin(owners[u.pin]!, u.pin)}
						>
							Simpan
						</Button>
					</Table.Cell>
				{/snippet}
			</DataTable>
		</Card>
	{/if}
	<Card>
		<div class="mb-3 flex flex-wrap items-end justify-between gap-3">
			<Field label="Cari pegawai" id="q"><Input id="q" bind:value={q} /></Field>
			<Button variant="outline" disabled={!withCard.length} onclick={() => print(withCard)}>
				Cetak {withCard.length} kartu
			</Button>
		</div>
		<DataTable
			columns={['Pegawai', 'Kartu barcode', 'Nomor di mesin', '']}
			rows={shown}
			empty="Tidak ada pegawai yang cocok."
		>
			{#snippet row(p)}
				<Table.Cell class="px-3 py-2">
					<p class="font-medium">{p.full_name}</p>
					<p class="text-xs text-muted-foreground">
						{p.employee_number}{p.profession ? `, ${p.profession}` : ''}
					</p>
				</Table.Cell>
				<Table.Cell class="px-3 py-2">{p.card_code ? 'Ada' : 'Belum ada'}</Table.Cell>
				<Table.Cell class="px-3 py-2 tabular-nums">{p.machine_pin ?? '-'}</Table.Cell>
				<Table.Cell class="px-3 py-2">
					<div class="flex flex-wrap justify-end gap-1.5">
						{#if p.card_code}
							<Button size="sm" variant="outline" onclick={() => print([p])}>Cetak</Button>
							<Button size="sm" variant="ghost" onclick={() => card(p, true)}>Ganti kartu</Button>
							<Button size="sm" variant="ghost" onclick={() => card(p, false)}>Cabut</Button>
						{:else}
							<Button size="sm" variant="outline" onclick={() => card(p, true)}>Buat kartu</Button>
						{/if}
						<Button
							size="sm"
							variant="ghost"
							onclick={() => {
								pin = p.machine_pin ?? '';
								failure = null;
								editing = p;
							}}
						>
							Nomor mesin
						</Button>
					</div>
				</Table.Cell>
			{/snippet}
		</DataTable>
	</Card>
</div>

<!-- On paper only, at the size of a bank card. -->
<div class="hidden flex-wrap gap-4 print:flex">
	{#each printing as p (p.employee_id)}
		<div
			class="flex h-[54mm] w-[86mm] break-inside-avoid flex-col justify-between rounded-lg border bg-white p-3 text-black"
		>
			<p class="text-center text-sm font-bold">{facility}</p>
			<div class="text-center">
				<p class="text-base font-bold">{p.full_name}</p>
				<p class="text-xs">{p.employee_number}{p.profession ? `, ${p.profession}` : ''}</p>
			</div>
			<Barcode text={p.card_code!} />
		</div>
	{/each}
</div>

{#if editing}
	<Dialog
		open
		title={`Nomor mesin ${editing.full_name}`}
		error={failure}
		onclose={() => (editing = null)}
	>
		<form class="grid gap-4" onsubmit={save}>
			<Field
				label="Nomor pegawai di mesin"
				id="pin"
				hint="Nomor yang dipakai saat sidik jari didaftarkan di mesin. Kosongkan untuk menghapus."
			>
				<Input id="pin" maxlength={24} bind:value={pin} />
			</Field>
			<FormActions label="Simpan" loading={busy} oncancel={() => (editing = null)} />
		</form>
	</Dialog>
{/if}
