<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- A blood group with its rhesus. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { t } from '@rosela/i18n';
	import { Field, Select } from '@rosela/ui';
	import { groups } from './blood.js';

	let {
		form = $bindable(),
		prefix = ''
	}: {
		form: { blood_group: Schemas['BloodGroup'] | ''; rhesus: Schemas['Rhesus'] };
		/** Before the ids, where a page has more than one of these. */
		prefix?: string;
	} = $props();
</script>

<Field label="Golongan darah" id={`${prefix}blood_group`}>
	<Select id={`${prefix}blood_group`} required bind:value={form.blood_group}>
		<option value="" disabled>Pilih</option>
		{#each groups as g (g)}
			<option value={g}>{t(`blood.group.${g}`)}</option>
		{/each}
	</Select>
</Field>
<Field label="Rhesus" id={`${prefix}rhesus`}>
	<Select id={`${prefix}rhesus`} bind:value={form.rhesus}>
		<option value="positive">{t('blood.rhesus.positive')}</option>
		<option value="negative">{t('blood.rhesus.negative')}</option>
	</Select>
</Field>
