<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Orders laboratory or radiology examinations for a visit; the children
     are the examinations to tick. -->
<script lang="ts">
	import { t } from '@rosela/i18n';
	import { Dialog, Field, Select, Textarea } from '@rosela/ui';
	import type { Snippet } from 'svelte';
	import FormActions from '#lib/components/form-actions.svelte';
	import type { NewOrder } from '#lib/orders.js';

	let {
		open = $bindable(),
		order = $bindable(),
		title,
		id,
		size,
		error,
		busy,
		ready = false,
		onsubmit,
		onclose,
		children
	}: {
		open: boolean;
		order: NewOrder;
		title: string;
		/** Prefix of the field ids. */
		id: string;
		size?: 'md' | 'lg';
		error: string | null;
		busy: boolean;
		/** Something outside `order.chosen` is ordered. */
		ready?: boolean;
		onsubmit: (e: SubmitEvent) => void;
		onclose: () => void;
		children: Snippet;
	} = $props();
</script>

<Dialog bind:open {title} {size} {error} {onclose}>
	<form class="grid gap-4" {onsubmit}>
		{@render children()}
		<Field label="Prioritas" id="{id}-priority">
			<Select id="{id}-priority" bind:value={order.priority}>
				<option value="routine">{t('lab.priority.routine')}</option>
				<option value="urgent">{t('lab.priority.urgent')}</option>
			</Select>
		</Field>
		<Field label="Informasi klinis (opsional)" id="{id}-note">
			<Textarea id="{id}-note" bind:value={order.note} rows={2} />
		</Field>
		<FormActions
			label="Kirim permintaan"
			loading={busy}
			disabled={order.chosen.length === 0 && !ready}
			oncancel={() => (open = false)}
		/>
	</form>
</Dialog>
