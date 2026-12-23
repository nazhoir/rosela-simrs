<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Signed-in shell: header with the facility switcher, navigation by permission. -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import { t } from '@rosela/i18n';
	import { Button, Select } from '@rosela/ui';
	import { onMount } from 'svelte';
	import { api } from '#lib/api.js';
	import Brand from '#lib/components/brand.svelte';
	import ThemeToggle from '#lib/components/theme-toggle.svelte';
	import { session } from '#lib/session.svelte.js';

	let { children } = $props();
	let menuOpen = $state(false);

	onMount(async () => {
		if (await session.load()) return;
		const { data } = await api.GET('/api/v1/setup/status');
		goto(resolve(data?.needs_setup ? '/setup' : '/login'));
	});

	const nav = [
		{ href: '/(app)', label: t('nav.home'), perm: null },
		{ href: '/(app)/units', label: t('nav.units'), perm: 'core.unit.read' },
		{ href: '/(app)/employees', label: t('nav.employees'), perm: 'core.employee.read' },
		{ href: '/(app)/tariffs', label: t('nav.tariffs'), perm: 'core.tariff.read' },
		{ href: '/(app)/icd10', label: t('nav.icd10'), perm: 'terminology.code.read' },
		{ href: '/(app)/audit', label: t('nav.audit'), perm: 'audit.event.read' },
		{
			href: '/(app)/settings/registry',
			label: t('nav.registry'),
			perm: 'telemetry.setting.manage'
		},
		{ href: '/(app)/settings/security', label: t('nav.security'), perm: null }
	] as const;

	// Signed out from another device or the session expired: back to sign-in.
	$effect(() => {
		if (session.ended) goto(resolve('/login'));
	});

	async function logout() {
		await session.logout();
		goto(resolve('/login'));
	}
</script>

{#if session.me}
	<div class="min-h-dvh md:grid md:grid-cols-[15rem_1fr]">
		<aside class="border-b bg-card md:min-h-dvh md:border-r md:border-b-0">
			<div class="flex h-14 items-center justify-between px-4">
				<a href={resolve('/(app)')}><Brand size={24} /></a>
				<Button
					class="md:hidden"
					variant="ghost"
					size="sm"
					onclick={() => (menuOpen = !menuOpen)}
					aria-expanded={menuOpen}
				>
					Menu
				</Button>
			</div>
			<nav class="{menuOpen ? 'block' : 'hidden'} px-2 pb-4 md:block" aria-label="Navigasi utama">
				{#each nav.filter((n) => !n.perm || session.can(n.perm)) as item (item.href)}
					<a
						href={resolve(item.href)}
						onclick={() => (menuOpen = false)}
						class="block rounded-md px-3 py-2 text-sm {page.url.pathname === resolve(item.href)
							? 'bg-secondary font-medium text-secondary-foreground'
							: 'text-muted-foreground hover:bg-muted hover:text-foreground'}"
					>
						{item.label}
					</a>
				{/each}
			</nav>
		</aside>
		<div class="min-w-0">
			<header class="flex h-14 items-center justify-between gap-3 border-b bg-card px-4">
				<label class="flex min-w-0 items-center gap-2 text-sm">
					<span class="hidden text-muted-foreground sm:inline">{t('facility.switch')}</span>
					<Select
						class="h-9 max-w-72"
						value={session.facilityId ?? ''}
						onchange={(e) => session.selectFacility(e.currentTarget.value)}
					>
						{#each session.me.facilities as f (f.facility.id)}
							<option value={f.facility.id}>{f.facility.name}</option>
						{/each}
					</Select>
				</label>
				<div class="flex items-center gap-1">
					{#if session.unreadNotices > 0}
						<a
							href={resolve('/(app)/settings/security')}
							class="rounded-md bg-secondary px-2 py-1 text-xs font-medium text-secondary-foreground"
						>
							{t('security.notices.unread', { count: session.unreadNotices })}
						</a>
					{/if}
					<span class="hidden text-sm text-muted-foreground sm:inline">
						{session.me.display_name}
					</span>
					<ThemeToggle />
					<Button variant="ghost" size="sm" onclick={logout}>{t('action.logout')}</Button>
				</div>
			</header>
			<main class="mx-auto max-w-6xl space-y-6 p-4 md:p-6">
				{#if session.facilityId}
					{#key session.facilityId}{@render children()}{/key}
				{:else}
					<p class="text-muted-foreground">
						Akun ini belum punya peran di fasyankes mana pun. Hubungi admin.
					</p>
				{/if}
			</main>
		</div>
	</div>
{:else}
	<div class="grid min-h-dvh place-items-center text-muted-foreground">Memuat…</div>
{/if}
