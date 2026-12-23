<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<script lang="ts">
	import { Alert } from '@rosela/ui';

	let { message }: { message: string | null } = $props();
</script>

{#if message}
	<Alert tone="danger">{message}</Alert>
{/if}
