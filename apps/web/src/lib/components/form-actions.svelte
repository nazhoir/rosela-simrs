<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The submit and cancel buttons at the end of a form in a dialog. -->
<script lang="ts">
	import { t } from '@rosela/i18n';
	import { Button } from '@rosela/ui';

	let {
		label = t('action.save'),
		loading = false,
		disabled = false,
		oncancel
	}: {
		label?: string;
		loading?: boolean;
		disabled?: boolean;
		oncancel: () => void;
	} = $props();
</script>

<div class="flex flex-wrap justify-end gap-2 border-t pt-4">
	<Button variant="outline" onclick={oncancel}>{t('action.cancel')}</Button>
	<Button type="submit" {loading} {disabled}>{label}</Button>
</div>
