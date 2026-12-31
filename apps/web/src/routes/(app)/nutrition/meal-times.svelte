<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- When the kitchen serves each meal. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { errorText, t } from '@rosela/i18n';
	import { Button, Card, Field, Input } from '@rosela/ui';
	import { api } from '#lib/api.js';
	import FormError from '#lib/components/form-error.svelte';
	import { session } from '#lib/session.svelte.js';
	import { meals } from './meals.js';

	let {
		times,
		onsaved
	}: { times: Schemas['MealTime'][]; onsaved: (times: Schemas['MealTime'][]) => void } = $props();

	let form = $state(
		Object.fromEntries(meals.map((m) => [m, times.find((x) => x.meal === m)?.at ?? '']))
	);
	let failure = $state<string | null>(null);
	let busy = $state(false);

	async function save(e: SubmitEvent) {
		e.preventDefault();
		busy = true;
		const { data, error } = await api.PUT('/api/v1/facilities/{facility_id}/nutrition/meal-times', {
			params: { path: { facility_id: session.facilityId! } },
			body: { items: meals.filter((m) => form[m]).map((meal) => ({ meal, at: form[meal]! })) }
		});
		busy = false;
		failure = error ? errorText(error) : null;
		if (data) onsaved(data.items);
	}
</script>

<Card title="Jam makan" description="Tampil di daftar makan dan cetakannya.">
	<FormError message={failure} />
	<form class="flex flex-wrap items-end gap-3" onsubmit={save}>
		{#each meals as m (m)}
			<Field label={t(`meal.${m}`)} id="time-{m}">
				<Input id="time-{m}" type="time" bind:value={form[m]} />
			</Field>
		{/each}
		<Button type="submit" variant="outline" loading={busy}>Simpan jam makan</Button>
	</form>
</Card>
