<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Attendance station: staff scan the barcode of their card to clock in and
     out. A scanner types the code and presses Enter; it can be typed too. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { Button, Input } from '@rosela/ui';
	import { call } from '#lib/api.js';
	import { clock } from '#lib/clock.svelte.js';
	import { device } from '#lib/device.svelte.js';

	const SHOWN_MS = 6000;
	const time = clock();
	const at = new Intl.DateTimeFormat('id-ID', {
		hour: '2-digit',
		minute: '2-digit',
		timeZone: 'Asia/Jakarta'
	});
	const words: Record<Schemas['CardScanResult'], string> = {
		clocked_in: 'Presensi masuk tercatat',
		clocked_out: 'Presensi pulang tercatat',
		again: 'Presensi masuk sudah tercatat',
		kept: 'Scan disimpan untuk diperiksa bagian SDM'
	};
	let code = $state('');
	let seen = $state<Schemas['CardScanned'] | null>(null);
	let failure = $state<string | null>(null);
	let busy = false;
	let clear: ReturnType<typeof setTimeout> | undefined;
	const tell = (iso: string | null | undefined) => (iso ? at.format(new Date(iso)) : '-');

	/** Keeps the field ready for the next card, wherever someone tapped. */
	function focus() {
		document.getElementById('code')?.focus();
	}
	$effect(() => {
		focus();
		const id = setInterval(focus, 1000);
		return () => clearInterval(id);
	});

	async function scan(e: SubmitEvent) {
		e.preventDefault();
		const text = code.trim();
		code = '';
		if (!text || busy) return;
		busy = true;
		const r = await call<Schemas['CardScanned']>('/api/v1/devices/attendance/scan', { code: text });
		busy = false;
		seen = r.data;
		failure = r.error;
		clearTimeout(clear);
		clear = setTimeout(() => {
			seen = null;
			failure = null;
		}, SHOWN_MS);
	}
</script>

<main class="grid min-h-dvh grid-rows-[auto_1fr_auto] gap-6 p-8 text-center">
	<header>
		<p class="text-xl font-bold">{device.me?.facility_name}</p>
		<p class="text-muted-foreground">{time.text}</p>
	</header>
	<section class="grid place-content-center gap-4" aria-live="polite">
		{#if seen}
			<p class="text-5xl font-extrabold">{seen.employee_name}</p>
			<p class="text-3xl">{words[seen.result]}</p>
			{#if seen.clock_in_at}
				<p class="text-2xl text-muted-foreground tabular-nums">
					Masuk {tell(seen.clock_in_at)} · Pulang {tell(seen.clock_out_at)}
					{#if seen.shift_code}· Shift {seen.shift_code}{/if}
				</p>
			{/if}
			{#if seen.result === 'clocked_in' && seen.late_minutes > 0}
				<p class="text-xl">Terlambat {seen.late_minutes} menit</p>
			{/if}
		{:else if failure}
			<p class="text-3xl font-bold text-destructive">{failure}</p>
		{:else}
			<p class="text-5xl font-extrabold">Pindai kartu pegawai</p>
			<p class="text-2xl text-muted-foreground">Untuk presensi masuk dan pulang</p>
		{/if}
	</section>
	<form class="mx-auto flex w-full max-w-md items-center gap-2" onsubmit={scan}>
		<Input
			id="code"
			aria-label="Kode kartu"
			placeholder="Kode kartu"
			autocomplete="off"
			bind:value={code}
		/>
		<Button type="submit">Catat</Button>
	</form>
</main>
