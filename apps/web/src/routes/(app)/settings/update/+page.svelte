<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Updating Rosela from the app (docs/updates.md). -->
<script lang="ts">
	import { t } from '@rosela/i18n';
	import { session } from '#lib/session.svelte.js';
	import ServerUpdateCard from '#lib/components/server-update-card.svelte';
</script>

<div>
	<h1 class="text-2xl font-extrabold">{t('nav.system_update')}</h1>
	<p class="text-sm text-muted-foreground">
		Pasang versi baru Rosela dari halaman ini. Data dicadangkan lebih dulu, dan versi lama
		dikembalikan bila versi baru gagal berjalan.
	</p>
</div>

{#if session.can('core.system.update')}
	<ServerUpdateCard />
{/if}
