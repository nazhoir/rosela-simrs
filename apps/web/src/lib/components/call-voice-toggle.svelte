<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Turns on saying a unit's queue calls on this computer, for units whose
     calls are said by their staff computers (see call-voice.svelte.ts). -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { t } from '@rosela/i18n';
	import { Checkbox } from '@rosela/ui';
	import { callVoice } from '#lib/call-voice.svelte.js';

	let { unit }: { unit: Schemas['Unit'] } = $props();
</script>

{#if unit.call_voice === 'devices'}
	<p class="text-sm text-muted-foreground">{t('call_voice.devices_only', { unit: unit.name })}</p>
{:else}
	<div class="grid gap-1">
		<label class="flex items-center gap-2 text-sm font-medium">
			<Checkbox
				checked={callVoice.units.includes(unit.id)}
				onchange={(e) => callVoice.set(unit.id, e.currentTarget.checked)}
			/>
			{t('call_voice.here', { unit: unit.name })}
		</label>
		<p class="pl-6 text-sm text-muted-foreground">{t('call_voice.here_help')}</p>
	</div>
{/if}
