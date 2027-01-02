<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
<!-- Signed-in shell of the approved design: side menu in groups
     (Pelayanan, Penunjang, Administrasi), header with the facility switcher,
     security notices and the account. Menu items follow permissions.
     The header stays at the top while the page scrolls. The side menu is the
     shadcn-svelte sidebar: its brand stays at the top and its items scroll
     on their own; below 768 px it opens as a drawer. -->
<script lang="ts">
	import { resolve } from '$app/paths';
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import { t } from '@rosela/i18n';
	import { Avatar, Button, Select, Separator, Sidebar } from '@rosela/ui';
	import { onMount, untrack } from 'svelte';
	import { api } from '#lib/api.js';
	import { callVoice } from '#lib/call-voice.svelte.js';
	import Brand from '#lib/components/brand.svelte';
	import Icon, { type IconName } from '#lib/components/icon.svelte';
	import MenuLink from '#lib/components/menu-link.svelte';
	import PasswordForm from '#lib/components/password-form.svelte';
	import ThemeToggle from '#lib/components/theme-toggle.svelte';
	import UpdateBanner from '#lib/components/update-banner.svelte';
	import { desktop } from '#lib/desktop.js';
	import { device } from '#lib/device.js';
	import { menuItemOf } from '#lib/menu.js';
	import { session } from '#lib/session.svelte.js';
	import { appVersion } from '#lib/version.js';

	let { children } = $props();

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
				{ href: '/(app)/guide', label: t('nav.guide'), icon: 'help', perm: null },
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
				{
					href: '/(app)/paper-records',
					label: t('nav.paper_records'),
					icon: 'paper_records',
					perm: 'filing.folder.read'
				},
				{
					href: '/(app)/appointments',
					label: t('nav.appointments'),
					icon: 'schedules',
					perm: 'visit.visit.read'
				},
				{
					href: '/(app)/checkups',
					label: t('nav.checkups'),
					icon: 'registry',
					perm: 'visit.visit.read'
				},
				{
					href: '/(app)/referrals',
					label: t('nav.referrals'),
					icon: 'registry',
					perm: 'visit.referral.manage'
				},
				{
					href: '/(app)/life-events',
					label: t('nav.life_events'),
					icon: 'hr',
					perm: 'emr.record.read'
				},
				{
					href: '/(app)/portal-messages',
					label: t('nav.portal_messages'),
					icon: 'help',
					perm: 'portal.message.answer'
				},
				{ href: '/(app)/queue', label: t('nav.queue'), icon: 'queue', perm: 'visit.visit.read' },
				{
					href: '/(app)/consultations',
					label: t('nav.consultations'),
					icon: 'bell',
					perm: 'emr.record.read'
				},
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
				{
					href: '/(app)/forms',
					label: t('nav.screening'),
					icon: 'screening',
					perm: 'emr.record.read'
				},
				{
					href: '/(app)/phrases',
					label: t('nav.phrases'),
					icon: 'report',
					perm: 'emr.phrase.manage'
				},
				{
					href: '/(app)/quality',
					label: t('nav.quality'),
					icon: 'report',
					perm: 'quality.record.create'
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
					href: '/(app)/drug-claims',
					label: t('nav.drug_claims'),
					icon: 'bpjs',
					perm: 'pharmacy.prescription.dispense'
				},
				{
					href: '/(app)/sales',
					label: t('nav.sales'),
					icon: 'cashier',
					perm: 'pharmacy.sale.read'
				},
				{
					href: '/(app)/laboratory',
					label: t('nav.laboratory'),
					icon: 'laboratory',
					perm: 'lab.order.read'
				},
				{
					href: '/(app)/environment-lab',
					label: t('nav.environment_lab'),
					icon: 'water',
					perm: ['envlab.sample.manage', 'envlab.result.validate', 'envlab.payment.record']
				},
				{
					href: '/(app)/blood',
					label: t('nav.blood'),
					icon: 'blood',
					perm: 'blood.stock.read'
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
					perm: ['pharmacy.stock.read', 'pharmacy.stock.request']
				},
				{
					href: '/(app)/supplies',
					label: t('nav.supplies'),
					icon: 'stock',
					perm: 'supply.request.create'
				},
				{
					href: '/(app)/shop',
					label: t('nav.shop'),
					icon: 'cashier',
					perm: 'shop.sale.read'
				},
				{
					href: '/(app)/assets',
					label: t('nav.assets'),
					icon: 'devices',
					perm: 'asset.work.request'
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
					href: '/(app)/receivables',
					label: t('nav.receivables'),
					icon: 'receivable',
					perm: ['billing.receivable.read', 'billing.guarantor.manage']
				},
				{
					href: '/(app)/payables',
					label: t('nav.payables'),
					icon: 'payable',
					perm: ['finance.payable.read', 'finance.payable.manage', 'finance.payable.validate']
				},
				{
					href: '/(app)/fees',
					label: t('nav.fees'),
					icon: 'fee',
					perm: ['finance.fee.read', 'finance.fee.manage']
				},
				{
					href: '/(app)/cashbook',
					label: t('nav.cashbook'),
					icon: 'cashbook',
					perm: [
						'finance.cash.manage',
						'finance.cost_request.create',
						'finance.cost_request.approve'
					]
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
					href: '/(app)/clock-devices',
					label: t('nav.clock_devices'),
					icon: 'clock_devices',
					perm: 'hr.clock.manage'
				},
				{
					href: '/(app)/personnel',
					label: t('nav.personnel'),
					icon: 'users',
					perm: 'hr.personnel.read'
				},
				{
					href: '/(app)/payroll',
					label: t('nav.payroll'),
					icon: 'cashier',
					perm: 'hr.payroll.manage'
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
				{
					href: '/(app)/library',
					label: t('nav.library'),
					icon: 'icd10',
					perm: 'library.title.read'
				},
				{
					href: '/(app)/letters',
					label: t('nav.letters'),
					icon: 'letters',
					perm: ['office.letter.read', 'office.letter.manage']
				},
				{
					href: '/(app)/parking',
					label: t('nav.parking'),
					icon: 'parking',
					perm: 'office.parking.manage'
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
					href: '/(app)/prolanis',
					label: t('nav.prolanis'),
					icon: 'employees',
					perm: 'bpjs.pcare.manage'
				},
				{
					href: '/(app)/bpjs-lookup',
					label: t('nav.bpjs_lookup'),
					icon: 'bpjs',
					perm: 'bpjs.participant.read'
				},
				{
					href: '/(app)/bpjs',
					label: t('nav.bpjs'),
					icon: 'bpjs',
					perm: 'integration.bpjs.manage'
				},
				{
					href: '/(app)/kemkes',
					label: t('nav.kemkes'),
					icon: 'satusehat',
					perm: 'integration.kemkes.manage'
				},
				{
					href: '/(app)/inhealth',
					label: t('nav.inhealth'),
					icon: 'receivable',
					perm: ['inhealth.letter.manage', 'integration.inhealth.manage']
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
				{
					href: '/(app)/reports/pivot',
					label: t('nav.pivot'),
					icon: 'statistics',
					// Any of these: each opens some of the data.
					perm: [
						'report.statistics.read',
						'finance.report.read',
						'pharmacy.stock.read',
						'supply.stock.read',
						'asset.asset.read'
					]
				},
				{
					href: '/(app)/settings/update',
					label: t('nav.system_update'),
					icon: 'update',
					perm: ['core.system.update', 'device:desktop']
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
		items: readonly {
			href: string;
			label: string;
			icon: IconName;
			perm: string | readonly string[] | null;
		}[];
	}[];
	function allowed(perm: string): boolean {
		if (perm === 'device:desktop') return device.isDesktop();
		if (perm === 'device:local') return desktop.isLocal && session.can('iam.user.manage');
		return session.can(perm);
	}
	const visible = $derived(
		groups
			.map((g) => ({
				...g,
				items: g.items.filter((i) => !i.perm || [i.perm].flat().some(allowed))
			}))
			.filter((g) => g.items.length > 0)
	);

	// The menu has more routes than TypeScript checks a union of literals
	// against resolve()'s overloads, so each route is typed as one of them.
	const pathOf = (route: string) => resolve(route as '/(app)');
	const home = resolve('/(app)');
	const ownItem = $derived(
		menuItemOf(
			page.url.pathname,
			visible.flatMap((g) => g.items.map((i) => pathOf(i.href))),
			home
		)
	);
	// A patient or an examination is under no menu item: it keeps the one it
	// was opened from.
	let openedFrom = $state<string>();
	$effect(() => {
		if (ownItem) openedFrom = ownItem === home ? undefined : ownItem;
	});
	const activeItem = $derived(ownItem ?? openedFrom);
	const initials = $derived(
		(session.me?.display_name ?? '')
			.split(/\s+/)
			.filter(Boolean)
			.slice(0, 2)
			.map((w) => w[0]!.toUpperCase())
			.join('')
	);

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
	<Sidebar.Provider>
		<Sidebar.Root>
			<Sidebar.Header class="border-b border-sidebar-border px-3 py-3">
				<a href={resolve('/(app)')} class="px-2 py-1 text-foreground"><Brand size={30} /></a>
			</Sidebar.Header>
			<Sidebar.Content>
				<nav aria-label="Navigasi utama" class="flex flex-col">
					{#each visible as group (group.label)}
						<Sidebar.Group>
							<Sidebar.GroupLabel>{group.label}</Sidebar.GroupLabel>
							<Sidebar.GroupContent>
								<Sidebar.Menu>
									{#each group.items as item (item.href)}
										<MenuLink
											route={item.href}
											active={pathOf(item.href) === activeItem}
											label={item.label}
											icon={item.icon}
										/>
									{/each}
								</Sidebar.Menu>
							</Sidebar.GroupContent>
						</Sidebar.Group>
					{/each}
				</nav>
			</Sidebar.Content>
			<Sidebar.Footer class="border-t border-sidebar-border px-4 py-3">
				<p class="text-xs text-muted-foreground">Rosela-SIMRS {appVersion}</p>
			</Sidebar.Footer>
		</Sidebar.Root>

		<Sidebar.Inset class="min-w-0">
			<header
				class="sticky top-0 z-20 flex min-h-16 flex-wrap items-center gap-x-3 gap-y-2 border-b bg-card/95 px-4 py-2.5 backdrop-blur supports-backdrop-filter:bg-card/80 lg:px-6 print:hidden"
			>
				<Sidebar.Trigger class="size-11 md:size-9" aria-label={t('nav.menu')} />
				<Separator orientation="vertical" class="hidden h-6 data-vertical:self-center md:block" />
				<label class="flex min-w-0 items-center gap-2.5" title={t('facility.switch')}>
					<Icon name="building" />
					<span class="sr-only">{t('facility.switch')}</span>
					<Select
						class="min-w-0 font-semibold"
						value={session.facilityId ?? ''}
						onchange={(e) => session.selectFacility(e.currentTarget.value)}
					>
						{#each session.me.facilities as f (f.facility.id)}
							<option value={f.facility.id}>{f.facility.name}</option>
						{/each}
					</Select>
				</label>
				<div class="ms-auto flex items-center gap-1.5">
					<Button
						variant="ghost"
						size="icon"
						href={resolve('/(app)/guide')}
						aria-label={t('nav.guide')}
						title={t('nav.guide')}
					>
						<Icon name="help" />
					</Button>
					<Button
						variant="ghost"
						size="icon"
						class="relative"
						href={resolve('/(app)/settings/security')}
						aria-label={session.unreadNotices > 0
							? t('header.notices_new', { count: session.unreadNotices })
							: t('header.notices')}
					>
						<Icon name="bell" />
						{#if session.unreadNotices > 0}
							<span class="absolute top-2.5 right-2.5 size-2 rounded-full bg-primary"></span>
						{/if}
					</Button>
					<ThemeToggle />
					<Avatar.Root class="size-9" aria-hidden="true">
						<Avatar.Fallback
							class="bg-secondary text-[13px] font-semibold text-secondary-foreground"
						>
							{initials}
						</Avatar.Fallback>
					</Avatar.Root>
					<span class="hidden flex-col leading-tight sm:flex">
						<span class="font-semibold">{session.me.display_name}</span>
						<span class="text-xs text-muted-foreground">
							{session.facility?.roles.join(', ') || session.me.username}
						</span>
					</span>
					<Button
						variant="ghost"
						size="icon"
						class="text-muted-foreground"
						aria-label={t('action.logout')}
						title={t('action.logout')}
						onclick={logout}
					>
						<Icon name="logout" />
					</Button>
				</div>
			</header>
			<!-- Sidebar.Inset is the page's <main>. -->
			<div
				class="mx-auto box-border flex w-full max-w-310 flex-1 flex-col gap-6 px-4 pt-7 pb-10 lg:px-6"
			>
				<UpdateBanner />
				{#if callVoice.units.length && callVoice.locked}
					<!-- Browsers only play sound after the page is clicked. -->
					<Button
						variant="outline"
						class="h-auto justify-between gap-3 border-primary/40 bg-primary/10 px-4 py-2 text-left font-normal whitespace-normal"
						onclick={() => callVoice.unlock()}
					>
						<span>{t('call_voice.locked')}</span>
						<span class="font-semibold">{t('call_voice.enable')}</span>
					</Button>
				{/if}
				{#if session.me.must_change_password}
					<PasswordForm required />
				{:else if session.facilityId}
					{#key session.facilityId}{@render children()}{/key}
				{:else}
					<p class="text-muted-foreground">{t('header.no_facility')}</p>
				{/if}
			</div>
		</Sidebar.Inset>
	</Sidebar.Provider>
{:else}
	<div class="grid min-h-dvh place-items-center text-muted-foreground">Memuat…</div>
{/if}
