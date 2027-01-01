<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The messages between a patient and the facility, oldest first, with the
     reader's own on the right. -->
<script lang="ts">
	import type { Schemas } from '@rosela/api-client';
	import { formatDateTime } from '@rosela/i18n';

	let { messages, mine }: { messages: Schemas['PortalMessage'][]; mine: 'patient' | 'staff' } =
		$props();
</script>

<ul class="grid gap-3 text-sm">
	{#each messages as m (m.id)}
		<li
			class="grid max-w-[85%] gap-1 rounded-lg p-3 {m.from_patient === (mine === 'patient')
				? 'justify-self-end bg-primary/10'
				: 'justify-self-start bg-muted'}"
		>
			<p class="whitespace-pre-line">{m.body}</p>
			<p class="text-xs text-muted-foreground">
				{m.author_name}, {formatDateTime(m.sent_at)}
			</p>
		</li>
	{/each}
</ul>
