<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- The secret of a new OAuth client, shown once until it is dismissed. -->
<script lang="ts" module>
	export interface ClientSecret {
		client_id: string;
		secret: string;
	}
</script>

<script lang="ts">
	import { Alert, Button } from '@rosela/ui';

	let { value = $bindable(), advice }: { value: ClientSecret | null; advice: string } = $props();
</script>

{#if value}
	<Alert tone="success">
		Client secret untuk <b>{value.client_id}</b>. {advice}
		<code class="mt-2 block break-all rounded bg-muted p-2">{value.secret}</code>
		<Button class="mt-2" variant="outline" onclick={() => (value = null)}>Sudah disimpan</Button>
	</Alert>
{/if}
