<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- First start of a kiosk or queue display: type the pairing code that an
     admin got under Administrasi, Perangkat. -->
<script lang="ts">
	import { t } from '@rosela/i18n';
	import { Button, Card, Field, Input } from '@rosela/ui';
	import { device } from './device.svelte.js';

	let code = $state('');
	let failure = $state<string | null>(null);
	let busy = $state(false);

	async function submit(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		failure = await device.pair(code);
		busy = false;
	}
</script>

<main class="grid min-h-dvh place-items-center bg-background p-8">
	<Card class="w-full max-w-md" title={t('kiosk.pair.title')} description={t('kiosk.pair.help')}>
		<form class="grid gap-4" onsubmit={submit} novalidate>
			<Field label={t('kiosk.pair.code')} id="pairing_code" error={failure ?? undefined}>
				<Input
					id="pairing_code"
					bind:value={code}
					autocomplete="off"
					autocapitalize="characters"
					class="h-14 text-center font-mono text-2xl tracking-[0.3em] uppercase"
					invalid={!!failure}
				/>
			</Field>
			<Button type="submit" size="lg" loading={busy}>{t('kiosk.pair.submit')}</Button>
		</form>
	</Card>
</main>
