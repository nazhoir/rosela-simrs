<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Saved settings as label and value pairs; an empty value reads as unset. -->
<script lang="ts">
	let { items }: { items: [label: string, value: string | null | undefined][] } = $props();
</script>

<dl class="grid gap-x-6 gap-y-3 text-sm sm:grid-cols-2 lg:grid-cols-3">
	{#each items as [label, value] (label)}
		<div class="grid min-w-0 content-start gap-0.5">
			<dt class="text-muted-foreground">{label}</dt>
			<dd class="break-words {value ? '' : 'text-muted-foreground'}">{value || 'Belum diisi'}</dd>
		</div>
	{/each}
</dl>
