<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The receipt and ticket printer of this counter, kept on this computer
     by the desktop app: a network printer (raw TCP, usually port 9100) or
     a printer the operating system exposes as a device or share. -->
<script lang="ts">
	import { Badge, Button, Card, Dialog, Field, Input, Select } from '@rosela/ui';
	import { onMount } from 'svelte';
	import FormActions from '#lib/components/form-actions.svelte';
	import Facts from '#lib/components/facts.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import { device, type Printer } from '#lib/device.js';

	const desktop = device.isDesktop();
	let kind = $state<'network' | 'device'>('network');
	let host = $state('');
	let port = $state('9100');
	let path = $state('');
	let paper = $state<Printer['paper']>('mm58');
	let cut = $state(true);
	let failure = $state<string | null>(null);
	let notice = $state<string | null>(null);
	let busy = $state(false);
	let editing = $state(false);
	let saved = $state<Printer | null>(null);

	onMount(async () => {
		if (!desktop) return;
		try {
			saved = await device.getPrinter();
		} catch (e) {
			failure = String(e);
		}
	});

	function start() {
		failure = null;
		notice = null;
		if (saved) {
			paper = saved.paper;
			cut = saved.cut;
			kind = saved.target.kind;
			if (saved.target.kind === 'network') {
				host = saved.target.host;
				port = String(saved.target.port);
			} else path = saved.target.path;
		}
		editing = true;
	}

	function current(): Printer | null {
		const n = Number(port);
		if (kind === 'network') {
			if (!host.trim() || !Number.isInteger(n) || n < 1 || n > 65535) {
				failure = 'Isi alamat printer dan port 1 sampai 65535.';
				return null;
			}
			return { target: { kind, host: host.trim(), port: n }, paper, cut };
		}
		if (!path.trim()) {
			failure = 'Isi nama perangkat atau share printer.';
			return null;
		}
		return { target: { kind, path: path.trim() }, paper, cut };
	}

	async function run(action: 'test' | 'save') {
		failure = null;
		notice = null;
		const p = current();
		if (!p) return;
		busy = true;
		try {
			if (action === 'test') {
				await device.printTest(p);
				notice = 'Halaman uji dikirim ke printer.';
			} else {
				await device.savePrinter(p);
				saved = p;
				editing = false;
				notice = 'Printer loket tersimpan di komputer ini.';
			}
		} catch (e) {
			failure = `Printer belum bisa dipakai: ${String(e)}`;
		}
		busy = false;
	}
</script>

<div>
	<h1 class="text-2xl font-extrabold">Printer loket</h1>
	<p class="text-sm text-muted-foreground">
		Printer struk thermal (ESC/POS) untuk tiket antrean, kartu pasien dan kuitansi di komputer ini.
	</p>
</div>

<FormError message={editing ? null : failure} />

{#if !desktop}
	<Card>
		<p class="text-sm text-muted-foreground">
			Printer loket diatur di aplikasi desktop Rosela-SIMRS. Di peramban, tiket dan kuitansi dicetak
			lewat dialog cetak.
		</p>
	</Card>
{:else}
	<Card title="Printer di komputer ini">
		<Facts
			items={[
				[
					'Printer',
					saved &&
						(saved.target.kind === 'network'
							? `${saved.target.host}:${saved.target.port}`
							: saved.target.path)
				],
				['Lebar kertas', saved && (saved.paper === 'mm58' ? '58 mm' : '80 mm')],
				['Potong kertas', saved && (saved.cut ? 'Ya' : 'Tidak')]
			]}
		/>
		<div class="mt-4 flex flex-wrap items-center gap-2">
			<Button onclick={start}>{saved ? 'Ubah printer' : 'Atur printer'}</Button>
			{#if notice}<Badge tone="success">{notice}</Badge>{/if}
		</div>
	</Card>
	<Card title="Pemindai barcode">
		<p class="text-sm text-muted-foreground">
			Pemindai barcode USB tidak perlu diatur. Di halaman Pendaftaran, pindai kartu berobat atau
			kartu BPJS kapan saja untuk mencari pasien.
		</p>
	</Card>
{/if}

<Dialog
	bind:open={editing}
	title="Printer loket"
	size="lg"
	error={failure}
	onclose={() => (failure = null)}
>
	<form class="grid gap-3" onsubmit={(e) => (e.preventDefault(), run('save'))}>
		<div class="grid gap-3 sm:grid-cols-2">
			<Field label="Sambungan" id="kind">
				<Select id="kind" bind:value={kind}>
					<option value="network">Jaringan (TCP)</option>
					<option value="device">Perangkat atau share</option>
				</Select>
			</Field>
			<Field label="Lebar kertas" id="paper">
				<Select id="paper" bind:value={paper}>
					<option value="mm58">58 mm</option>
					<option value="mm80">80 mm</option>
				</Select>
			</Field>
			{#if kind === 'network'}
				<Field label="Alamat printer" id="host">
					<Input id="host" bind:value={host} placeholder="192.168.1.50" />
				</Field>
				<Field label="Port" id="port">
					<Input id="port" inputmode="numeric" bind:value={port} />
				</Field>
			{:else}
				<Field label="Perangkat atau share" id="path">
					<Input id="path" bind:value={path} placeholder="/dev/usb/lp0 atau \\localhost\POS58" />
				</Field>
			{/if}
		</div>
		<label class="flex items-center gap-2 text-sm">
			<input type="checkbox" bind:checked={cut} />
			Potong kertas sesudah mencetak
		</label>
		<div class="flex flex-wrap items-center gap-2">
			<Button variant="outline" onclick={() => run('test')} loading={busy}>
				Cetak halaman uji
			</Button>
			{#if notice}<Badge tone="success">{notice}</Badge>{/if}
		</div>
		<FormActions loading={busy} oncancel={() => (editing = false)} />
	</form>
</Dialog>
