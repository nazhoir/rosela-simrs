<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Updating Rosela from the app (docs/updates.md). -->
<script lang="ts">
	import { t } from '@rosela/i18n';
	import { session } from '#lib/session.svelte.js';
	import AppUpdateCard from '#lib/components/app-update-card.svelte';
	import ServerUpdateCard from '#lib/components/server-update-card.svelte';
	import { desktop } from '#lib/desktop.js';

	const admin = $derived(session.can('core.system.update'));
</script>

<div>
	<h1 class="text-2xl font-extrabold">{t('nav.system_update')}</h1>
	<p class="text-sm text-muted-foreground">
		Pasang versi baru Rosela dari halaman ini. Data dicadangkan lebih dulu, dan versi lama
		dikembalikan bila versi baru gagal berjalan.
	</p>
</div>

{#if admin && !desktop.isLocal}
	<ServerUpdateCard />
{/if}
<!-- In the single-PC mode the app holds the server and all its data. -->
{#if desktop.present && (admin || !desktop.isLocal)}
	<AppUpdateCard />
{/if}
