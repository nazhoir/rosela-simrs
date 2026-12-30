<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Whether an entry of a reference list is in use. -->
<script lang="ts">
	import { Badge } from '@rosela/ui';

	let { active }: { active: boolean } = $props();
</script>

<Badge tone={active ? 'success' : 'neutral'}>{active ? 'Aktif' : 'Nonaktif'}</Badge>
