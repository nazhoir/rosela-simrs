<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Signed-in shell of the approved design: side menu in groups
     (Pelayanan, Penunjang, Administrasi), header with the facility switcher,
     security notices and the account. Menu items follow permissions. -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import { t } from '@rosela/i18n';
	import { onMount, untrack } from 'svelte';
	import { api } from '#lib/api.js';
	import { callVoice } from '#lib/call-voice.svelte.js';
	import Brand from '#lib/components/brand.svelte';
	import Icon, { type IconName } from '#lib/components/icon.svelte';
	import PasswordForm from '#lib/components/password-form.svelte';
	import ThemeToggle from '#lib/components/theme-toggle.svelte';
	import { desktop } from '#lib/desktop.js';
	import { device } from '#lib/device.js';
	import { session } from '#lib/session.svelte.js';

	let { children } = $props();
	let menuOpen = $state(false);

	onMount(async () => {
		if (await session.load()) return;
		const { data } = await api.GET('/api/v1/setup/status');
		goto(resolve(data?.needs_setup ? '/setup' : '/login'));
	});

	// Queue calls said on this computer, for the units chosen on it.
	$effect(() => {
		const facility = session.facilityId;
		const allowed = session.can('visit.visit.read');
		untrack(() => callVoice.attach(facility, allowed));
	});
	$effect(() => () => callVoice.detach());

	// Signed out from another device or the session expired: back to sign-in.
	$effect(() => {
		if (session.ended) goto(resolve('/login'));
	});

	const groups = [
		{
			label: t('nav.group.services'),
			items: [
				{ href: '/(app)', label: t('nav.home'), icon: 'home', perm: null },
				{
					href: '/(app)/attendance',
					label: t('nav.attendance'),
					icon: 'clock',
					perm: 'hr.attendance.record'
				},
				{
					href: '/(app)/registration',
					label: t('nav.registration'),
					icon: 'registration',
					perm: 'patient.patient.read'
				},
				{ href: '/(app)/queue', label: t('nav.queue'), icon: 'queue', perm: 'visit.visit.read' },
				{
					href: '/(app)/service-queue',
					label: t('nav.service_queue'),
					icon: 'queue',
					perm: 'visit.ticket.manage'
				},
				{
					href: '/(app)/emergency',
					label: t('nav.emergency'),
					icon: 'emergency',
					perm: 'emergency.arrival.register'
				},
				{
					href: '/(app)/inpatient',
					label: t('nav.inpatient'),
					icon: 'inpatient',
					perm: 'visit.visit.read'
				},
				{
					href: '/(app)/surgery',
					label: t('nav.surgery'),
					icon: 'surgery',
					perm: 'visit.visit.read'
				},
				{ href: '/(app)/visits', label: t('nav.visits'), icon: 'visits', perm: 'visit.visit.read' }
			]
		},
		{
			label: t('nav.group.support'),
			items: [
				{
					href: '/(app)/pharmacy',
					label: t('nav.pharmacy'),
					icon: 'pharmacy',
					perm: 'pharmacy.prescription.read'
				},
				{
					href: '/(app)/laboratory',
					label: t('nav.laboratory'),
					icon: 'laboratory',
					perm: 'lab.order.read'
				},
				{
					href: '/(app)/radiology',
					label: t('nav.radiology'),
					icon: 'radiology',
					perm: 'radiology.order.read'
				},
				{
					href: '/(app)/nutrition',
					label: t('nav.nutrition'),
					icon: 'nutrition',
					perm: 'visit.visit.read'
				},
				{
					href: '/(app)/stock',
					label: t('nav.stock'),
					icon: 'stock',
					perm: 'pharmacy.stock.read'
				},
				{
					href: '/(app)/icd10',
					label: t('nav.icd10'),
					icon: 'icd10',
					perm: 'terminology.code.read'
				},
				{ href: '/(app)/drugs', label: t('nav.drugs'), icon: 'drugs', perm: 'pharmacy.drug.read' }
			]
		},
		{
			label: t('nav.group.admin'),
			items: [
				{
					href: '/(app)/cashier',
					label: t('nav.cashier'),
					icon: 'cashier',
					perm: 'billing.invoice.read'
				},
				{
					href: '/(app)/claims',
					label: t('nav.claims'),
					icon: 'claim',
					perm: 'claim.claim.read'
				},
				{
					href: '/(app)/hr',
					label: t('nav.hr'),
					icon: 'hr',
					perm: 'hr.attendance.read'
				},
				{
					href: '/(app)/finance',
					label: t('nav.finance'),
					icon: 'finance',
					perm: 'finance.report.read'
				},
				{
					href: '/(app)/bank',
					label: t('nav.bank'),
					icon: 'bank',
					perm: 'billing.statement.reconcile'
				},
				{ href: '/(app)/units', label: t('nav.units'), icon: 'units', perm: 'core.unit.read' },
				{
					href: '/(app)/employees',
					label: t('nav.employees'),
					icon: 'employees',
					perm: 'core.employee.read'
				},
				{
					href: '/(app)/schedules',
					label: t('nav.schedules'),
					icon: 'schedules',
					perm: 'core.employee.read'
				},
				{
					href: '/(app)/wards',
					label: t('nav.wards'),
					icon: 'wards',
					perm: 'inpatient.ward.manage'
				},
				{
					href: '/(app)/tariffs',
					label: t('nav.tariffs'),
					icon: 'tariffs',
					perm: 'core.tariff.read'
				},
				{ href: '/(app)/users', label: t('nav.users'), icon: 'users', perm: 'iam.user.read' },
				{ href: '/(app)/roles', label: t('nav.roles'), icon: 'roles', perm: 'iam.user.read' },
				{
					href: '/(app)/devices',
					label: t('nav.devices'),
					icon: 'devices',
					perm: 'iam.device.manage'
				},
				{
					href: '/(app)/satusehat',
					label: t('nav.satusehat'),
					icon: 'satusehat',
					perm: 'integration.satusehat.read'
				},
				{
					href: '/(app)/bpjs',
					label: t('nav.bpjs'),
					icon: 'bpjs',
					perm: 'integration.bpjs.manage'
				},
				{
					href: '/(app)/statistics',
					label: t('nav.statistics'),
					icon: 'statistics',
					perm: 'report.statistics.read'
				},
				{
					href: '/(app)/reports',
					label: t('nav.reports'),
					icon: 'report',
					perm: 'report.statistics.read'
				},
				{ href: '/(app)/audit', label: t('nav.audit'), icon: 'audit', perm: 'audit.event.read' },
				{
					href: '/(app)/settings/registry',
					label: t('nav.registry'),
					icon: 'registry',
					perm: 'telemetry.setting.manage'
				},
				{
					href: '/(app)/settings/fhir',
					label: t('nav.fhir_clients'),
					icon: 'registry',
					perm: 'fhir.client.manage'
				},
				{
					href: '/(app)/settings/sso',
					label: t('nav.sso_clients'),
					icon: 'key',
					perm: 'iam.sso_client.manage'
				},
				{
					href: '/(app)/settings/printer',
					label: t('nav.printer'),
					icon: 'printer',
					perm: 'device:desktop'
				},
				{
					href: '/(app)/settings/local-server',
					label: t('nav.local_server'),
					icon: 'database',
					perm: 'device:local'
				},
				{ href: '/(app)/settings/security', label: t('nav.security'), icon: 'security', perm: null }
			]
		}
	] as const satisfies readonly {
		label: string;
		items: readonly { href: string; label: string; icon: IconName; perm: string | null }[];
	}[];
	const visible = $derived(
		groups
			.map((g) => ({
				...g,
				items: g.items.filter((i) =>
					i.perm === 'device:desktop'
						? device.isDesktop()
						: i.perm === 'device:local'
							? desktop.isLocal && session.can('iam.user.manage')
							: !i.perm || session.can(i.perm)
				)
			}))
			.filter((g) => g.items.length > 0)
	);
	const initials = $derived(
		(session.me?.display_name ?? '')
			.split(/\s+/)
			.filter(Boolean)
			.slice(0, 2)
			.map((w) => w[0]!.toUpperCase())
			.join('')
	);

	// The menu has more routes than TypeScript checks a union of literals
	// against resolve()'s overloads, so the route is typed as one of them.
	const link = (route: (typeof groups)[number]['items'][number]['href']) =>
		resolve(route as '/(app)');

	async function logout() {
		await session.logout();
		goto(resolve('/login'));
	}
</script>

<svelte:window
	onpointerdown={() => {
		if (callVoice.units.length && callVoice.locked) void callVoice.unlock();
	}}
/>

{#if session.me}
	<div class="flex min-h-dvh bg-background text-foreground">
		<!-- Side menu: always visible from 1024 px, a drawer below that. -->
		{#if menuOpen}
			<button
				class="fixed inset-0 z-30 bg-foreground/30 lg:hidden"
				aria-label={t('nav.close_menu')}
				onclick={() => (menuOpen = false)}
			></button>
		{/if}
		<aside
			class="fixed inset-y-0 left-0 z-40 flex w-62 flex-col gap-0.5 border-r bg-card px-3 py-4 transition-transform lg:static lg:translate-x-0 {menuOpen
				? 'translate-x-0'
				: '-translate-x-full'}"
		>
			<a href={resolve('/(app)')} class="px-3 pt-1 pb-2.5 text-foreground"><Brand size={30} /></a>
			<nav aria-label="Navigasi utama" class="flex flex-col gap-0.5">
				{#each visible as group (group.label)}
					<p class="mx-3 mt-3.5 mb-1 text-xs font-semibold text-muted-foreground">{group.label}</p>
					{#each group.items as item (item.href)}
						<a
							href={link(item.href)}
							aria-current={page.url.pathname === link(item.href) ? 'page' : undefined}
							onclick={() => (menuOpen = false)}
							class="flex min-h-10 items-center gap-3 rounded-md px-3 text-sm {page.url.pathname ===
							link(item.href)
								? 'bg-secondary font-semibold text-secondary-foreground'
								: 'text-muted-foreground hover:bg-muted hover:text-foreground'}"
						>
							<Icon name={item.icon} />
							<span>{item.label}</span>
						</a>
					{/each}
				{/each}
			</nav>
			<p class="mx-3 mt-auto pt-5 text-xs text-muted-foreground">Rosela-SIMRS 0.1</p>
		</aside>

		<div class="flex min-w-0 flex-1 flex-col">
			<header
				class="flex min-h-16 flex-wrap items-center gap-x-4 gap-y-3 border-b bg-card px-4 py-2.5 lg:px-6"
			>
				<button
					class="grid size-11 place-items-center rounded-md hover:bg-muted lg:hidden"
					aria-label={t('nav.menu')}
					aria-expanded={menuOpen}
					onclick={() => (menuOpen = !menuOpen)}
				>
					<Icon name="menu" />
				</button>
				<label
					class="flex h-11 min-w-0 items-center gap-2.5 rounded-md bg-muted px-3"
					title={t('facility.switch')}
				>
					<Icon name="building" />
					<span class="sr-only">{t('facility.switch')}</span>
					<select
						class="min-w-0 cursor-pointer appearance-none bg-transparent pe-1 font-semibold outline-offset-4"
						value={session.facilityId ?? ''}
						onchange={(e) => session.selectFacility(e.currentTarget.value)}
					>
						{#each session.me.facilities as f (f.facility.id)}
							<option value={f.facility.id}>{f.facility.name}</option>
						{/each}
					</select>
					<svg
						width="16"
						height="16"
						viewBox="0 0 24 24"
						fill="none"
						stroke="currentColor"
						stroke-width="2"
						aria-hidden="true"
					>
						<path d="M6 9l6 6 6-6" />
					</svg>
				</label>
				<div class="ms-auto flex items-center gap-2">
					<a
						href={resolve('/(app)/settings/security')}
						class="relative grid size-11 place-items-center rounded-md hover:bg-muted"
						aria-label={session.unreadNotices > 0
							? t('header.notices_new', { count: session.unreadNotices })
							: t('header.notices')}
					>
						<Icon name="bell" />
						{#if session.unreadNotices > 0}
							<span class="absolute top-2.5 right-2.5 size-2 rounded-full bg-primary"></span>
						{/if}
					</a>
					<ThemeToggle />
					<span
						class="grid size-9 place-items-center rounded-full bg-secondary text-[13px] font-semibold text-secondary-foreground"
						aria-hidden="true"
					>
						{initials}
					</span>
					<span class="hidden flex-col leading-tight sm:flex">
						<span class="font-semibold">{session.me.display_name}</span>
						<span class="text-xs text-muted-foreground">
							{session.facility?.roles.join(', ') || session.me.username}
						</span>
					</span>
					<button
						class="grid size-11 place-items-center rounded-md text-muted-foreground hover:bg-muted hover:text-foreground"
						aria-label={t('action.logout')}
						title={t('action.logout')}
						onclick={logout}
					>
						<Icon name="logout" />
					</button>
				</div>
			</header>
			<main
				class="mx-auto box-border flex w-full max-w-310 flex-1 flex-col gap-6 px-4 pt-7 pb-10 lg:px-6"
			>
				{#if callVoice.units.length && callVoice.locked}
					<!-- Browsers only play sound after the page is clicked. -->
					<button
						type="button"
						class="flex items-center justify-between gap-3 rounded-lg border border-primary/40 bg-primary/10 px-4 py-2 text-left text-sm"
						onclick={() => callVoice.unlock()}
					>
						<span>{t('call_voice.locked')}</span>
						<span class="font-semibold">{t('call_voice.enable')}</span>
					</button>
				{/if}
				{#if session.me.must_change_password}
					<PasswordForm required />
				{:else if session.facilityId}
					{#key session.facilityId}{@render children()}{/key}
				{:else}
					<p class="text-muted-foreground">{t('header.no_facility')}</p>
				{/if}
			</main>
		</div>
	</div>
{:else}
	<div class="grid min-h-dvh place-items-center text-muted-foreground">Memuat…</div>
{/if}
