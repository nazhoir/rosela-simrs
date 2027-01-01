<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The server's update: look for a newer release, choose when it goes in,
     and follow it. The work is done by the update agent on the server, so
     this page can be closed; while the server is away it shows the last
     step it heard of and keeps asking. -->
<script lang="ts">
	import { errorText, formatDateTime, isApiErrorBody, t } from '@rosela/i18n';
	import type { Schemas } from '@rosela/api-client';
	import { Alert, Button, Card, Dialog, Field, Progress, Select, Spinner } from '@rosela/ui';
	import { onMount } from 'svelte';
	import { api } from '#lib/api.js';
	import { openExternal } from '#lib/browser.js';
	import Facts from '#lib/components/facts.svelte';
	import FormActions from '#lib/components/form-actions.svelte';
	import FormError from '#lib/components/form-error.svelte';
	import { serverUpdate } from '#lib/server-update.svelte.js';
	import { updateSteps } from '#lib/update-steps.js';

	let info = $state<Schemas['SystemUpdate'] | null>(null);
	let failure = $state<string | null>(null);
	let busy = $state<'check' | 'start' | 'cancel' | null>(null);
	let checked = $state(false);
	/** True while the server does not answer during an update. */
	let away = $state(false);
	let confirming = $state(false);
	let delay = $state('5');

	const job = $derived(info?.job ?? null);
	const running = $derived(job !== null && !job.ended);
	const offer = $derived(info?.offer ?? null);
	const steps = $derived(job ? updateSteps(job.phase) : []);

	const reason = (code: string) => t(`system.update.reason.${code}`);

	/** The agent's reasons have a text of their own. */
	function explain(error: unknown): string {
		const refused =
			isApiErrorBody(error) &&
			error.error.code === 'system.update_refused' &&
			error.error.params.message;
		return refused ? reason(refused) : errorText(error);
	}

	async function load() {
		try {
			const { data, error } = await api.GET('/api/v1/system/update');
			if (data) info = data;
			// Behind a proxy a server that is away answers with an error page.
			else if (!running || isApiErrorBody(error)) failure = explain(error);
			away = running && !data;
		} catch {
			if (running) away = true;
			else failure = t('common.network');
		}
	}

	onMount(() => {
		let timer: ReturnType<typeof setTimeout>;
		let gone = false;
		const follow = async () => {
			await load();
			if (!gone) timer = setTimeout(follow, running ? 2_000 : 30_000);
		};
		void follow();
		wake = () => {
			clearTimeout(timer);
			void follow();
		};
		return () => {
			gone = true;
			clearTimeout(timer);
		};
	});
	/** Asks again at once, so that a started update is followed closely. */
	let wake = () => {};

	async function act(
		name: NonNullable<typeof busy>,
		call: () => Promise<{ data?: Schemas['SystemUpdate']; error?: unknown }>
	): Promise<boolean> {
		failure = null;
		busy = name;
		let ok = false;
		try {
			const { data, error } = await call();
			if (data) {
				info = data;
				ok = true;
			} else failure = explain(error);
		} catch {
			failure = t('common.network');
		}
		busy = null;
		return ok;
	}

	async function check() {
		checked = await act('check', () => api.POST('/api/v1/system/update/check'));
	}

	async function start(e: SubmitEvent) {
		e.preventDefault();
		if (!offer) return;
		const body = { version: offer.version, delay_minutes: Number(delay) };
		if (await act('start', () => api.POST('/api/v1/system/update/start', { body }))) {
			confirming = false;
			wake();
			void serverUpdate.refresh();
		}
	}

	async function cancel() {
		if (await act('cancel', () => api.POST('/api/v1/system/update/cancel'))) {
			void serverUpdate.refresh();
		}
	}
</script>

<FormError message={confirming ? null : failure} />

{#if !info}
	{#if !failure}<p class="text-muted-foreground">Memuat…</p>{/if}
{:else}
	<Card title="Server">
		<div class="space-y-4">
			<Facts
				items={[
					['Versi terpasang', info.version],
					['Terakhir diperiksa', info.checked_at ? formatDateTime(info.checked_at) : 'Belum pernah']
				]}
			/>
			{#if !info.available && !away}
				<Alert>{reason('unavailable')}</Alert>
			{:else if !running}
				{#if offer}
					<div class="space-y-3 rounded-md border p-4">
						<div>
							<p class="font-semibold">Versi {offer.version} tersedia</p>
							{#if offer.page}
								<Button
									variant="link"
									class="h-auto p-0 font-medium text-primary underline"
									onclick={() => openExternal(offer.page!)}
								>
									Lihat catatan rilis
								</Button>
							{/if}
						</div>
						{#if offer.blocked}
							<Alert>{reason(offer.blocked)}</Alert>
						{:else}
							<Button onclick={() => ((failure = null), (confirming = true))}>
								Perbarui ke {offer.version}
							</Button>
						{/if}
					</div>
				{:else if checked}
					<Alert tone="success">Server sudah memakai versi terbaru.</Alert>
				{/if}
				<Button
					variant="outline"
					loading={busy === 'check'}
					disabled={busy !== null}
					onclick={check}
				>
					Periksa pembaruan
				</Button>
			{/if}
		</div>
	</Card>
{/if}

{#if job}
	<Card title={running ? `Memperbarui ke ${job.to}` : 'Pembaruan terakhir'}>
		<div class="space-y-4" aria-live="polite">
			{#if running}
				{#if away}
					<Alert>
						Server sedang berhenti untuk diperbarui. Halaman ini tersambung lagi sendiri; jangan
						matikan komputer server.
					</Alert>
				{/if}
				<ol class="space-y-2 text-sm">
					{#each steps as step (step.phase)}
						<li
							class="flex items-center gap-3"
							aria-current={step.state === 'now' ? 'step' : undefined}
						>
							<span class="grid size-5 shrink-0 place-items-center" aria-hidden="true">
								{#if step.state === 'now'}<Spinner />{:else if step.state === 'done'}✓{:else}·{/if}
							</span>
							<span
								class={step.state === 'now'
									? 'font-semibold'
									: step.state === 'next'
										? 'text-muted-foreground'
										: ''}
							>
								{t(`system.update.phase.${step.phase}`)}
								{#if step.state === 'now' && step.phase === 'waiting'}
									(mulai {formatDateTime(job.planned_at)})
								{/if}
								{#if step.state === 'done'}<span class="sr-only">(selesai)</span>{/if}
							</span>
						</li>
					{/each}
				</ol>
				{#if job.phase === 'preparing' && job.progress !== null && job.progress !== undefined}
					<Progress value={job.progress} aria-label="Kemajuan persiapan" />
				{/if}
				{#if job.cancellable && !away}
					<Button
						variant="outline"
						loading={busy === 'cancel'}
						disabled={busy !== null}
						onclick={cancel}
					>
						Batalkan pembaruan
					</Button>
				{/if}
			{:else if job.phase === 'done'}
				<Alert tone="success">Server sudah diperbarui dari {job.from} ke {job.to}.</Alert>
			{:else if job.phase === 'cancelled'}
				<p class="text-sm">Pembaruan ke {job.to} dibatalkan. Tidak ada yang berubah.</p>
			{:else}
				<Alert tone="danger">
					{#if job.phase === 'rolled_back'}
						<strong>Pembaruan ke {job.to} gagal; versi {job.from} dikembalikan.</strong>
						Data sama seperti sesaat sebelum pembaruan, jadi pekerjaan bisa dilanjutkan.
					{:else if job.phase === 'broken'}
						<strong>Pembaruan ke {job.to} gagal dan versi lama belum bisa dikembalikan.</strong>
						Server perlu diperiksa langsung; langkahnya ada di docs/updates.md. Jangan hapus cadangan.
					{:else}
						<strong>Pembaruan ke {job.to} tidak dijalankan.</strong> Tidak ada yang berubah di server.
					{/if}
					{#if job.error}<span class="mt-2 block">{reason(job.error)}</span>{/if}
				</Alert>
			{/if}

			{#each job.warnings as warning (warning)}<Alert>{reason(warning)}</Alert>{/each}

			{#if !running}
				<Facts
					items={[
						['Mulai', formatDateTime(job.started_at)],
						['Selesai', job.finished_at ? formatDateTime(job.finished_at) : null],
						...(job.failed_in
							? [['Gagal saat', t(`system.update.phase.${job.failed_in}`)] as [string, string]]
							: [])
					]}
				/>
			{/if}
			{#if job.detail}
				<details class="text-sm">
					<summary class="cursor-pointer text-muted-foreground">Rincian teknis</summary>
					<pre
						class="mt-2 max-h-80 overflow-auto rounded-md border bg-muted p-3 text-xs whitespace-pre-wrap">{job.detail}</pre>
				</details>
			{/if}
		</div>
	</Card>
{/if}

<Dialog
	bind:open={confirming}
	title={`Perbarui server ke ${offer?.version ?? ''}`}
	description="Semua fasyankes di server ini berhenti beberapa menit, termasuk kiosk, layar antrean dan aplikasi HP."
	error={failure}
	onclose={() => (failure = null)}
>
	<form class="grid gap-4" onsubmit={start}>
		<Field
			label="Kapan server berhenti"
			id="delay"
			hint="Semua pengguna yang sedang masuk diberi tahu agar menyimpan pekerjaannya. Pengunduhan dimulai sekarang."
		>
			<Select id="delay" bind:value={delay}>
				<option value="0">Segera setelah unduhan selesai</option>
				<option value="5">5 menit lagi</option>
				<option value="15">15 menit lagi</option>
				<option value="30">30 menit lagi</option>
				<option value="60">1 jam lagi</option>
			</Select>
		</Field>
		<ul class="list-disc space-y-1 ps-5 text-sm text-muted-foreground">
			<li>Data dicadangkan sebelum server berhenti.</li>
			<li>Bila versi baru gagal berjalan, versi lama dan datanya dikembalikan otomatis.</li>
			<li>Pembaruan bisa dibatalkan selama server belum berhenti.</li>
		</ul>
		<FormActions
			label="Mulai pembaruan"
			loading={busy === 'start'}
			disabled={busy !== null}
			oncancel={() => (confirming = false)}
		/>
	</form>
</Dialog>
