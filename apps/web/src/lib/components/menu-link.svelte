<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- One item of the side menu. On a phone the menu is a drawer, which
     closes when an item is chosen. -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { Sidebar } from '@rosela/ui';
	import Icon, { type IconName } from './icon.svelte';

	let {
		route,
		active,
		label,
		icon
	}: {
		/** A route of the app, such as '/(app)/queue'. */
		route: string;
		/** The open page is this item's or belongs to it. */
		active: boolean;
		label: string;
		icon: IconName;
	} = $props();
	const sidebar = Sidebar.useSidebar();
	// The menu has more routes than TypeScript checks a union of literals
	// against resolve()'s overloads, so the route is typed as one of them.
	const current = $derived(page.url.pathname === resolve(route as '/(app)'));
</script>

<Sidebar.MenuItem>
	<Sidebar.MenuButton isActive={active} class="data-active:font-semibold">
		{#snippet child({ props })}
			<a
				href={resolve(route as '/(app)')}
				{...props}
				aria-current={current ? 'page' : active ? 'true' : undefined}
				onclick={() => sidebar.isMobile && sidebar.setOpenMobile(false)}
			>
				<Icon name={icon} />
				<span>{label}</span>
			</a>
		{/snippet}
	</Sidebar.MenuButton>
</Sidebar.MenuItem>
