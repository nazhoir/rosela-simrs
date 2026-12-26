<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Single-PC mode of the desktop app: where the data is, its backups and
     restores, and the way back to the choice of mode. -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { Alert, Badge, Button, Card, Checkbox, Dialog, Field, Input } from '@rosela/ui';
	import { onMount } from 'svelte';
	import FormActions from '#lib/components/form-actions.svelte';
	import Facts from '#lib/components/facts.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import {
		desktop,
		formatSize,
		localServer,
		type Backup,
		type LocalSettings,
		type LocalStatus
	} from '#lib/desktop.js';

	let status = $state<LocalStatus | null>(null);
	let backups = $state<Backup[]>([]);
	let settings = $state<LocalSettings | null>(null);
	let keep = $state('14');
	let editing = $state(false);
	/** The dialog edits a copy of the settings. */
	let draft = $state<LocalSettings | null>(null);
	let failure = $state<string | null>(null);
	let notice = $state<string | null>(null);
	let busy = $state<string | null>(null);
	let confirming = $state<string | null>(null);

	const when = new Intl.DateTimeFormat('id-ID', { dateStyle: 'full', timeStyle: 'short' });

	async function refresh() {
		status = await localServer.status();
		backups = await localServer.backups();
		settings = await localServer.settings();
	}

	onMount(async () => {
		if (!desktop.isLocal) return;
		try {
			await refresh();
		} catch (e) {
			failure = String(e);
		}
	});

	function start() {
		if (!settings) return;
		draft = { ...settings };
		keep = String(settings.keep_backups);
		failure = null;
		notice = null;
		editing = true;
	}

	async function act(name: string, run: () => Promise<void>) {
		failure = null;
		notice = null;
		busy = name;
		try {
			await run();
		} catch (e) {
			failure = String(e);
		}
		busy = null;
	}

	const backupNow = () =>
		act('backup', async () => {
			const b = await localServer.backupNow();
			notice = `Cadangan dibuat: ${b.file_name} (${formatSize(b.size_bytes)}).`;
			backups = await localServer.backups();
		});

	const restore = (b: Backup) =>
		act(`restore:${b.file_name}`, async () => {
			// The app restarts on the restored data.
			await localServer.restore(b.file_name);
		});

	const pickFolder = () =>
		act('pick', async () => {
			const dir = await localServer.pickBackupDir();
			if (dir && draft) draft.backup_dir = dir;
		});

	const save = () =>
		act('save', async () => {
			if (!draft) return;
			const n = Number(keep);
			if (!Number.isInteger(n) || n < 1 || n > 365) {
				failure = 'Jumlah cadangan yang disimpan harus 1 sampai 365.';
				return;
			}
			await localServer.saveSettings({ ...draft, keep_backups: n });
			editing = false;
			await refresh();
			notice = 'Pengaturan cadangan tersimpan.';
		});
</script>

<div>
	<h1 class="text-2xl font-extrabold">Data dan cadangan</h1>
	<p class="text-sm text-muted-foreground">
		Rosela berjalan di komputer ini saja: database, server dan cadangannya.
	</p>
</div>

<FormError message={editing ? null : failure} />
{#if notice}<Alert tone="success">{notice}</Alert>{/if}

{#if !desktop.isLocal}
	<Card>
		<p class="text-sm text-muted-foreground">
			Halaman ini hanya untuk aplikasi desktop yang dipakai di satu komputer saja.
		</p>
	</Card>
{:else if status && settings}
	<Card title="Tempat data">
		<dl class="grid gap-2 text-sm sm:grid-cols-[12rem_1fr]">
			<dt class="text-muted-foreground">Status server</dt>
			<dd><Badge>{status.state === 'ready' ? 'Berjalan' : status.state}</Badge></dd>
			<dt class="text-muted-foreground">Folder data</dt>
			<dd class="font-mono text-xs break-all">{status.data_dir}</dd>
			<dt class="text-muted-foreground">Folder cadangan</dt>
			<dd class="font-mono text-xs break-all">{status.backup_dir}</dd>
		</dl>
		<p class="mt-3 text-sm text-muted-foreground">
			Hanya komputer ini yang bisa membuka data. Simpan juga salinan cadangan di luar komputer ini,
			misalnya di flashdisk atau folder yang tersinkron ke cloud, agar data tidak hilang bila
			komputer rusak.
		</p>
	</Card>

	<Card title="Cadangan">
		<div class="space-y-4">
			<div class="flex flex-wrap items-center gap-3">
				<Button loading={busy === 'backup'} disabled={busy !== null} onclick={backupNow}>
					Cadangkan sekarang
				</Button>
				<p class="text-sm text-muted-foreground">
					Server berhenti beberapa detik selama pencadangan. Simpan pekerjaan yang sedang dibuka
					lebih dulu.
				</p>
			</div>
			{#if backups.length === 0}
				<p class="text-sm text-muted-foreground">Belum ada cadangan.</p>
			{:else}
				<ul class="divide-y rounded-md border">
					{#each backups as b (b.file_name)}
						<li class="flex flex-wrap items-center justify-between gap-3 px-4 py-3 text-sm">
							<div>
								<p class="font-medium">{when.format(new Date(b.created_at * 1000))}</p>
								<p class="text-xs text-muted-foreground">
									{b.file_name} · {formatSize(b.size_bytes)}
								</p>
							</div>
							{#if confirming === b.file_name}
								<div class="flex flex-wrap items-center gap-2">
									<span class="text-destructive">Ganti semua data dengan cadangan ini?</span>
									<Button
										size="sm"
										variant="destructive"
										loading={busy === `restore:${b.file_name}`}
										disabled={busy !== null}
										onclick={() => restore(b)}
									>
										Ya, pulihkan
									</Button>
									<Button size="sm" variant="ghost" onclick={() => (confirming = null)}>
										Batal
									</Button>
								</div>
							{:else}
								<Button
									size="sm"
									variant="outline"
									disabled={busy !== null}
									onclick={() => (confirming = b.file_name)}
								>
									Pulihkan
								</Button>
							{/if}
						</li>
					{/each}
				</ul>
				<p class="text-xs text-muted-foreground">
					Memulihkan mengganti semua data dengan isi cadangan, lalu memulai ulang aplikasi. Data
					sebelum pemulihan tetap disimpan di folder data dengan akhiran .before-restore.
				</p>
			{/if}
		</div>
	</Card>

	<Card title="Pengaturan cadangan">
		<Facts
			items={[
				['Cadangan otomatis', settings.daily_backup ? 'Sekali sehari' : 'Mati'],
				['Cadangan yang disimpan', String(settings.keep_backups)],
				['Folder cadangan', settings.backup_dir ?? 'Folder bawaan']
			]}
		/>
		<div class="mt-4">
			<Button variant="outline" onclick={start}>Ubah pengaturan</Button>
		</div>
	</Card>

	<Card title="Cara menjalankan">
		<p class="text-sm text-muted-foreground">
			Bila praktik bertambah besar dan butuh beberapa komputer, Rosela bisa dipasang di server dan
			aplikasi ini disambungkan ke sana.
		</p>
		<div class="mt-3">
			<Button variant="outline" href={resolve('/desktop')}>Ubah cara menjalankan</Button>
		</div>
	</Card>
{/if}

<Dialog
	bind:open={editing}
	title="Pengaturan cadangan"
	size="lg"
	error={failure}
	onclose={() => (failure = null)}
>
	{#if draft}
		<form class="grid gap-4" onsubmit={(e) => (e.preventDefault(), save())}>
			<label class="flex items-center gap-2 text-sm">
				<Checkbox bind:checked={draft.daily_backup} />
				Cadangkan otomatis sekali sehari, saat aplikasi dibuka atau ditutup
			</label>
			<div class="grid gap-4 sm:grid-cols-2">
				<Field label="Jumlah cadangan yang disimpan" id="keep">
					<Input id="keep" inputmode="numeric" bind:value={keep} />
				</Field>
				<Field
					label="Folder cadangan"
					id="backup-dir"
					hint="Kosongkan untuk memakai folder bawaan di folder data."
				>
					<div class="flex gap-2">
						<Input
							id="backup-dir"
							value={draft.backup_dir ?? ''}
							oninput={(e) => draft && (draft.backup_dir = e.currentTarget.value || null)}
						/>
						<Button type="button" variant="outline" disabled={busy !== null} onclick={pickFolder}>
							Pilih
						</Button>
					</div>
				</Field>
			</div>
			<FormActions
				loading={busy === 'save'}
				disabled={busy !== null}
				oncancel={() => (editing = false)}
			/>
		</form>
	{/if}
</Dialog>
