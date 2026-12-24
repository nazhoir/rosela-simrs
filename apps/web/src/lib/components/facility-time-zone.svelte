<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The active facility's time zone; system admins can change it. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
	import { Select } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import { session } from '#lib/session.svelte.js';

	let { facility }: { facility: Schemas['Facility'] } = $props();
	const canChange = $derived(
		session.me?.facilities.some((f) => f.permissions.includes('core.facility.create')) ?? false
	);
	let failure = $state<string | null>(null);

	async function change(e: Event) {
		const zone = (e.currentTarget as HTMLSelectElement).value as Schemas['FacilityTimeZone'];
		failure = null;
		const { error } = await api.PUT('/api/v1/facilities/{facility_id}/time-zone', {
			params: { path: { facility_id: facility.id } },
			body: { time_zone: zone }
		});
		if (error) failure = errorText(error);
		await session.load();
	}
</script>

{#if canChange}
	<Select aria-label="Zona waktu" value={facility.time_zone} onchange={change}>
		{#each ['wib', 'wita', 'wit'] as z (z)}
			<option value={z}>{t(`facility.time_zone.${z}`)}</option>
		{/each}
	</Select>
	{#if failure}<p class="text-xs text-destructive">{failure}</p>{/if}
{:else}
	{t(`facility.time_zone.${facility.time_zone}`)}
{/if}
